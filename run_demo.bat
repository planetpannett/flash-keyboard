@echo off
rem Opens Flash Keyboard with sample data. Nothing is sent to a keyboard.
cd /d "%~dp0"
cargo run --release -- --demo cable
