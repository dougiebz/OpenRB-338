# The Audio Unit (AUv2) of OpenRB-338: free-audio's clap-wrapper around the CLAP plugin that
# crates/orb-plugin builds. scripts/package-plugin-au-macos.sh runs this; macOS only.
#
#   cmake -S crates/orb-plugin/au -B BUILD -DOPENRB_CLAP=/abs/path/OpenRB-338.clap
#   cmake --build BUILD --config Release
#
# The result is BUILD/OpenRB-338.component with the .clap copied inside it, so the component is
# all a host needs. clap-wrapper is MIT; it downloads the CLAP SDK (MIT) and Apple's
# AudioUnitSDK (Apache 2.0) at configure time. Nothing of them is committed here.
cmake_minimum_required(VERSION 3.21)

set(CMAKE_OSX_DEPLOYMENT_TARGET "11.0" CACHE STRING "as scripts/build.sh")
project(OpenRB338AudioUnit VERSION 0.1.0 LANGUAGES C CXX OBJC OBJCXX)

if (NOT APPLE)
    message(FATAL_ERROR "the Audio Unit builds on macOS only")
endif ()
if (NOT DEFINED OPENRB_CLAP OR NOT EXISTS "${OPENRB_CLAP}")
    message(FATAL_ERROR "pass -DOPENRB_CLAP=/abs/path/OpenRB-338.clap (the built CLAP bundle)")
endif ()

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CLAP_WRAPPER_DOWNLOAD_DEPENDENCIES ON CACHE BOOL "fetch the CLAP SDK and the AudioUnitSDK")
set(CLAP_WRAPPER_BUILD_AUV2 ON CACHE BOOL "the AUv2 wrapper")
set(CLAP_WRAPPER_BUILD_TESTS OFF CACHE BOOL "")

include(FetchContent)
FetchContent_Declare(
    clap-wrapper
    GIT_REPOSITORY https://github.com/free-audio/clap-wrapper.git
    # v0.17.0
    GIT_TAG 806bba0a5f792e3966b99c1561ab9952d3316d7c
)
FetchContent_MakeAvailable(clap-wrapper)

add_library(openrb338_auv2 MODULE)
# One component for the whole CLAP: clap-wrapper's build helper (`--fromclap`) reads the CLAP's
# factory and writes one AudioComponents entry per plugin in it, each opening its plugin by
# index: the instrument (0) and the four effect plugins (1..4, this fork's addition, task-351).
# The type comes from each plugin's first CLAP feature (`instrument` gives aumu,
# `audio-effect` aufx). SUBTYPE_CODE and INSTRUMENT_TYPE are not passed: with a multi-plugin
# CLAP the helper would give every entry the same codes and fail on the duplicate. Without the
# CLAP factory extension `clap.plugin-factory-info-as-auv2.draft0`, which nice-plug's CLAP
# entry does not offer, the helper names each subtype from a hash of the CLAP id, so
# scripts/package-plugin-au-macos.sh sets the permanent subtypes in the component's Info.plist
# after the build, by entry name:
#
#   aumu Rb38 Orb3  OpenRB-338 (the instrument, as before)
#   aufx RbPc Orb3  OpenRB-338 PCF
#   aufx RbDl Orb3  OpenRB-338 Delay
#   aufx RbDs Orb3  OpenRB-338 Distortion
#   aufx RbCm Orb3  OpenRB-338 Compressor
#
# The four-character codes name the units to every host (and to `auval -v aumu Rb38 Orb3`):
# they must never change once a project has been saved with a unit. The entry points do not
# hold the codes (the wrapper reads the type from the description the host opens it with), so
# setting them in the Info.plist is all a code takes.
target_add_auv2_wrapper(
    TARGET openrb338_auv2
    OUTPUT_NAME "OpenRB-338"
    BUNDLE_IDENTIFIER "net.emphased.openrb338.auv2"
    BUNDLE_VERSION "${PROJECT_VERSION}"
    MANUFACTURER_NAME "OpenRB-338"
    MANUFACTURER_CODE "Orb3"
    MACOS_EMBEDDED_CLAP_LOCATION "${OPENRB_CLAP}"
)
