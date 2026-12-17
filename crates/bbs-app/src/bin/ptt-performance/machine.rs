use std::time::Duration;

use anyhow::Result;
use gpui::Window;
use windows::Win32::{
    Foundation::FILETIME,
    System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes},
};

pub fn describe_processor() {
    let processor = std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_default();
    let threads = std::thread::available_parallelism().map_or(0, usize::from);
    println!("processor: {processor}, {threads} threads");
}

pub fn describe_graphics(window: &Window) {
    let Some(specs) = window.gpu_specs() else {
        println!("graphics: unknown");
        return;
    };
    let emulated = if specs.is_software_emulated {
        " (emulated by the processor)"
    } else {
        ""
    };
    println!(
        "graphics: {}{emulated}, driver {} {}",
        specs.device_name, specs.driver_name, specs.driver_info
    );
}

pub struct ProcessorTimes {
    all: Duration,
    idle: Duration,
    this_program: Duration,
}

impl ProcessorTimes {
    pub fn now() -> Result<Self> {
        let [mut idle, mut kernel_and_idle, mut user] = [FILETIME::default(); 3];
        let [mut created, mut exited, mut own_kernel, mut own_user] = [FILETIME::default(); 4];
        unsafe {
            GetSystemTimes(Some(&mut idle), Some(&mut kernel_and_idle), Some(&mut user))?;
            GetProcessTimes(
                GetCurrentProcess(),
                &mut created,
                &mut exited,
                &mut own_kernel,
                &mut own_user,
            )?;
        }
        Ok(Self {
            all: duration(kernel_and_idle) + duration(user),
            idle: duration(idle),
            this_program: duration(own_kernel) + duration(own_user),
        })
    }

    pub fn load_since(&self, earlier: &Self) -> Load {
        let all = (self.all - earlier.all).as_secs_f64();
        let percent = |time: Duration| 100.0 * time.as_secs_f64() / all;
        let idle = self.idle - earlier.idle;
        let this_program = percent(self.this_program - earlier.this_program);
        Load {
            this_program,
            other_programs: (100.0 - percent(idle) - this_program).max(0.0),
        }
    }
}

pub struct Load {
    pub this_program: f64,
    pub other_programs: f64,
}

fn duration(time: FILETIME) -> Duration {
    let ticks = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Duration::from_nanos(ticks * 100)
}
