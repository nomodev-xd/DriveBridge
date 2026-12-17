#!/bin/sh
set -e
echo "deb [signed-by=/usr/share/drivebridge/key.asc] https://nomodev-xd.github.io/DriveBridge/apt stable main" > /etc/apt/sources.list.d/drivebridge.list
