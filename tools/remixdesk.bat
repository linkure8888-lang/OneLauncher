@echo off
rem RemixClient — скрытый запуск программ.
rem Перетащи .exe на этот файл — окно откроется на невидимом столе (RemixDesk).
if "%~1"=="" (
    echo Перетащи .exe на remixdesk.bat — прога откроется невидимо.
    echo Чтобы закрыть всё запущенное там: remixdesk.bat kill
    pause
    exit /b
)
if /i "%~1"=="kill" (
    powershell -ExecutionPolicy Bypass -File "%~dp0remixdesk.ps1" kill
    pause
    exit /b
)
powershell -ExecutionPolicy Bypass -File "%~dp0remixdesk.ps1" start "%~1"
echo.
echo Запущено на скрытом столе RemixDesk.
echo Посмотреть, что там:     remixdesk.bat shot
echo Закрыть всё:             remixdesk.bat kill
pause
