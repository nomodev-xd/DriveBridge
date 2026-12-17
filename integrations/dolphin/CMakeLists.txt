cmake_minimum_required(VERSION 3.22)
project(drivebridge-overlay CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_AUTOMOC ON)

set(QT_MAJOR_VERSION 6)
find_package(ECM REQUIRED NO_MODULE)
set(CMAKE_MODULE_PATH ${ECM_MODULE_PATH})
find_package(Qt6 REQUIRED COMPONENTS Core)
include(KDEInstallDirs)
find_package(KF6KIO REQUIRED)

add_library(drivebridgeoverlay MODULE overlay.cpp)
set_target_properties(drivebridgeoverlay PROPERTIES PREFIX "")
target_link_libraries(drivebridgeoverlay PRIVATE Qt6::Core KF6::KIOCore)
install(TARGETS drivebridgeoverlay DESTINATION ${KDE_INSTALL_PLUGINDIR}/kf6/overlayicon)
