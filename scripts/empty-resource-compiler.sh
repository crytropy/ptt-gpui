#!/bin/sh
for argument in "$@"; do
  if [ "$argument" = -V ]; then
    echo 'OVERVIEW: Resource Converter'
    echo 'no-preprocess'
    exit 0
  fi
done
while [ $# -gt 0 ]; do
  case "$1" in
    /fo | -fo | /FO)
      shift
      : > "$1"
      ;;
  esac
  shift
done
