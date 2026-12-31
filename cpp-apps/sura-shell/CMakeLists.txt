cmake_minimum_required(VERSION 3.16)
project(sura-shell LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

find_package(Qt6 REQUIRED COMPONENTS Quick QuickControls2)
find_package(X11 REQUIRED)

add_executable(sura-shell
    main.cpp
    backend.cpp
    backend.h
    qml/qml.qrc
)

target_link_libraries(sura-shell PRIVATE
    Qt6::Quick
    Qt6::QuickControls2
    X11::X11
)

install(TARGETS sura-shell RUNTIME DESTINATION /usr/bin)
install(DIRECTORY qml/ DESTINATION /usr/share/sura-shell/qml)
