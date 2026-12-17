# Darkwolf native messaging example

This optional example connects the included unpacked extension to a local
status-only host. Installation does not register the host automatically.

1. Open PowerShell in this example folder.
2. Register the current-user Chromium host.

       & .\host\register-windows.ps1 -Executable .\host\darkwolf-native-probe.exe

3. In Darkwolf, open the extensions manager, enable developer mode and load
   the extension folder as an unpacked extension.
4. Open **Darkwolf Native Probe** and choose **Run check**.

To unregister the host, run the following command before removing the example.

    & .\host\register-windows.ps1 -Remove

The host accepts only the pinned example extension origin and supports ping
and status. Native hosts run with your user privileges. This example does not
grant filesystem, shell or agent access.
