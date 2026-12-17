cat > /etc/yum.repos.d/drivebridge.repo <<'REPO'
[drivebridge]
name=DriveBridge
baseurl=https://nomodev-xd.github.io/DriveBridge/rpm
enabled=1
gpgcheck=0
repo_gpgcheck=1
gpgkey=file:///usr/share/drivebridge/key.asc
REPO
