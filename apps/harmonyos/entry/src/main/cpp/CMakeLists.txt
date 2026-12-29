cmake_minimum_required(VERSION 3.16)
project(pluriaboard_ohos LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

add_library(pluriaboard_ohos SHARED
    pluriaboard_napi.cpp
)

target_include_directories(pluriaboard_ohos PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/include
)

# Expects prebuilt Rust libpluriaboard_ffi.so in libs/${OHOS_ARCH}/
target_link_libraries(pluriaboard_ohos PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}/../../../libs/${OHOS_ARCH}/libpluriaboard_ffi.so
    libace_napi.z.so
)
