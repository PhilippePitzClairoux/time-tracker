# Systemd Time Tracker
Are you tired of always wondering how much time per day/week
you spend at work on your linux computer ? Well look no further!

This application looks through the systemd journal to find all
previous boot sessions (and their duration) and then displays them
in your terminal.

## How to use
```bash
boot-tracker -h
```
```
List systemd boots, their ID and their duration!

Usage: boot-tracker [OPTIONS]

Options:
  -m, --max-boots <MAX_BOOTS>  Maximum number of boots to list (can take a long time if yous tore alot of logs locally) [default: 18446744073709551615]
      --boot-id <BOOT_ID>      Calculate specified boot id duration
      --current-session        Calculate current session time
  -h, --help                   Print help
  -V, --version                Print version
```

### Get last 14 boots
```bash
boot-tracker -m 14 # get last 14 entries (~2 weeks)
```

### Get current boot duration
```bash
boot-tracker -c
```
```
Searching systemd journal for the last 1 boot...

 |             Boot ID              |             Started On              | Lasted for |
 ---------------------------------------------------------------------------------------
 | ac93eb7892354869b33b7feb5d88ca3b |  2025-11-26 07:37:55.982592 -05:00  |  27h 34m   |
 ---------------------------------------------------------------------------------------

A total of 1 record(s) was displayed (took 1ms)
```
