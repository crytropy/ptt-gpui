use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use russh::client::{self, KeyboardInteractiveAuthResponse, Msg};
use russh::keys::known_hosts::{known_host_keys_path, learn_known_hosts_path};
use russh::keys::{HashAlg, PublicKey, PublicKeyOrCertificate};
use russh::{Channel, ChannelMsg, Disconnect};

use crate::connection::{
    ConnectOptions, Lines, NetError, SshStep, collect_until_hang_up, start_recording,
};
use crate::person_only::{is_this_machine, started_by_agent_or_ci};
use crate::ssh_endpoint::SshEndpoint;

const TERMINAL: &str = "vt100";
const COLUMNS: u32 = 80;
const ROWS: u32 = 24;
const LONGEST_QUESTIONING: usize = 8;
const LONGEST_GOODBYE: Duration = Duration::from_secs(1);

pub(crate) async fn run(
    endpoint: &SshEndpoint,
    options: &ConnectOptions,
    lines: Lines,
) -> Result<(), NetError> {
    let Lines {
        established_tx,
        incoming_tx,
        mut outgoing_rx,
    } = lines;
    if started_by_agent_or_ci() && !is_this_machine(endpoint.host()) {
        return Err(NetError::OnlyAPersonMayConnect);
    }
    let known_hosts = options
        .known_hosts
        .as_deref()
        .ok_or(NetError::NoKnownHostsFile)?;
    let mut sent_early = Vec::new();
    let opening = open_shell(endpoint, known_hosts);
    let opened = tokio::select! {
        opened = tokio::time::timeout(options.connect_timeout, opening) => opened,
        () = collect_until_hang_up(&mut outgoing_rx, &mut sent_early) => return Ok(()),
    };
    let Shell {
        session,
        mut channel,
        downstream_so_far,
    } = opened.map_err(|_| NetError::ConnectTimedOut)??;
    let _ = established_tx.send(());
    let mut recorder = start_recording(options.record_to.as_deref())?;
    let mut deliver = |bytes: Vec<u8>| -> Result<bool, NetError> {
        if let Some(recorder) = recorder.as_mut() {
            recorder.record_downstream(&bytes).map_err(NetError::Io)?;
        }
        Ok(incoming_tx.send(bytes).is_ok())
    };
    if !downstream_so_far.is_empty() && !deliver(downstream_so_far)? {
        return hang_up(session, &channel).await;
    }
    if !sent_early.is_empty() {
        channel.data_bytes(sent_early).await?;
    }

    loop {
        tokio::select! {
            message = channel.wait() => match message {
                Some(ChannelMsg::Data { data }) => {
                    if !deliver(data.to_vec())? {
                        return hang_up(session, &channel).await;
                    }
                }
                Some(ChannelMsg::Eof | ChannelMsg::Close) => return Ok(()),
                Some(_) => {}
                None => return session.await,
            },
            keys = outgoing_rx.recv() => match keys {
                Some(bytes) => channel.data_bytes(bytes).await?,
                None => return hang_up(session, &channel).await,
            },
        }
    }
}

async fn hang_up(session: client::Handle<Checker>, channel: &Channel<Msg>) -> Result<(), NetError> {
    let goodbye = async {
        let _ = channel.close().await;
        let _ = session.disconnect(Disconnect::ByApplication, "", "").await;
        let _ = session.await;
    };
    let _ = tokio::time::timeout(LONGEST_GOODBYE, goodbye).await;
    Ok(())
}

struct Shell {
    session: client::Handle<Checker>,
    channel: Channel<Msg>,
    downstream_so_far: Vec<u8>,
}

async fn open_shell(endpoint: &SshEndpoint, known_hosts: &Path) -> Result<Shell, NetError> {
    let checker = Checker {
        host: endpoint.host().to_owned(),
        port: endpoint.port(),
        known_hosts: known_hosts.to_owned(),
    };
    let config = Arc::new(client::Config::default());
    let mut session = client::connect(config, (endpoint.host(), endpoint.port()), checker).await?;
    log_in(&mut session, endpoint.user()).await?;
    let mut channel = session.channel_open_session().await?;
    let mut downstream_so_far = Vec::new();
    channel
        .request_pty(true, TERMINAL, COLUMNS, ROWS, 0, 0, &[])
        .await?;
    wait_for_success(
        &mut session,
        &mut channel,
        &mut downstream_so_far,
        SshStep::Pty,
    )
    .await?;
    channel.request_shell(true).await?;
    wait_for_success(
        &mut session,
        &mut channel,
        &mut downstream_so_far,
        SshStep::Shell,
    )
    .await?;
    Ok(Shell {
        session,
        channel,
        downstream_so_far,
    })
}

async fn log_in(session: &mut client::Handle<Checker>, user: &str) -> Result<(), NetError> {
    if session.authenticate_none(user).await?.success() {
        return Ok(());
    }
    let mut reply = session
        .authenticate_keyboard_interactive_start(user, None)
        .await?;
    for questions_left in (0..=LONGEST_QUESTIONING).rev() {
        reply = match reply {
            KeyboardInteractiveAuthResponse::Success => return Ok(()),
            KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } if questions_left > 0 => {
                let empty_answers = vec![String::new(); prompts.len()];
                session
                    .authenticate_keyboard_interactive_respond(empty_answers)
                    .await?
            }
            KeyboardInteractiveAuthResponse::InfoRequest { .. }
            | KeyboardInteractiveAuthResponse::Failure { .. } => break,
        };
    }
    Err(NetError::SshRefused(SshStep::LogIn))
}

async fn wait_for_success(
    session: &mut client::Handle<Checker>,
    channel: &mut Channel<Msg>,
    downstream: &mut Vec<u8>,
    step: SshStep,
) -> Result<(), NetError> {
    loop {
        match channel.wait().await {
            Some(ChannelMsg::Success) => return Ok(()),
            Some(ChannelMsg::Data { data }) => downstream.extend_from_slice(&data),
            Some(ChannelMsg::Failure | ChannelMsg::Eof | ChannelMsg::Close) => {
                return Err(NetError::SshRefused(step));
            }
            Some(_) => {}
            None => {
                session.await?;
                return Err(NetError::SshRefused(step));
            }
        }
    }
}

struct Checker {
    host: String,
    port: u16,
    known_hosts: PathBuf,
}

impl Checker {
    fn trust(&self, key: &PublicKey) -> Result<(), NetError> {
        let path = &self.known_hosts;
        let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();
        let remembered =
            known_host_keys_path(&self.host, self.port, path).map_err(NetError::KnownHosts)?;
        if remembered.iter().any(|(_, remembered)| remembered == key) {
            return Ok(());
        }
        if !remembered.is_empty() {
            return Err(NetError::HostKeyChanged { fingerprint });
        }
        learn_known_hosts_path(&self.host, self.port, key, path).map_err(NetError::KnownHosts)?;
        tracing::warn!(
            "first time at {}:{}; remembered its SSH host key {fingerprint} in {}",
            self.host,
            self.port,
            path.display()
        );
        Ok(())
    }
}

impl client::Handler for Checker {
    type Error = NetError;

    async fn check_server_key(
        &mut self,
        server_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        match server_key {
            PublicKeyOrCertificate::PublicKey { key, .. } => self.trust(key).map(|()| true),
            PublicKeyOrCertificate::Certificate(_) => Ok(false),
        }
    }
}
