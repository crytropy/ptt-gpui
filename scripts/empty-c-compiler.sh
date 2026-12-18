#!/bin/sh
while [ $# -gt 0 ]; do
  case "$1" in
    -out:* | /OUT:* | /out:*)
      : > "${1#*:}"
      ;;
    -o)
      shift
      : > "$1"
      ;;
    -o*)
      : > "${1#-o}"
      ;;
  esac
  shift
done
