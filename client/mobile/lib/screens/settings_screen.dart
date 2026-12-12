import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mobile/device_settings.dart';
import 'package:mobile/settings_notification.dart';

class SettingsPanel extends StatefulWidget {
  const SettingsPanel({super.key, required this.settings});

  final DeviceSettings settings;

  @override
  SettingsPanelState createState() => SettingsPanelState();
}

class SettingsPanelState extends State<SettingsPanel> {
  late String ipAddress = widget.settings.hostName;
  late String tenant = widget.settings.tenant;
  ColorScheme selectedColorScheme = const ColorScheme.light();

  void handleChange() {
    debugPrint('Sending IP Address: $ipAddress');

    SettingsNotification(ipAddress, selectedColorScheme, tenant).dispatch(context);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: const Text('Settings'),
      ),
      body: Padding(
        padding: const EdgeInsets.all(16.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Device ID:',
              style: TextStyle(
                fontSize: 18,
                fontWeight: FontWeight.bold,
              ),
            ),
            Row(
              children: [
                Expanded(child: SelectableText(widget.settings.deviceId, key: const Key('deviceId'))),
                IconButton(
                  icon: const Icon(Icons.copy),
                  tooltip: 'Copy device id',
                  onPressed: () {
                    Clipboard.setData(ClipboardData(text: widget.settings.deviceId));
                    ScaffoldMessenger.of(context).showSnackBar(
                      const SnackBar(content: Text('Device id copied')),
                    );
                  },
                ),
              ],
            ),
            const Text('Give this id to an admin to register your badge on this device.'),
            const SizedBox(height: 16),
            const Text(
              'Server Address:',
              style: TextStyle(
                fontSize: 18,
                fontWeight: FontWeight.bold,
              ),
            ),
            TextFormField(
              onChanged: (value) {
                setState(() {
                  ipAddress = value;
                  handleChange();
                });
              },
              initialValue: ipAddress,
              decoration: const InputDecoration(
                hintText: 'e.g. http://192.168.1.28:8080',
              ),
            ),
            const SizedBox(height: 16),
            const Text(
              'Organization:',
              style: TextStyle(
                fontSize: 18,
                fontWeight: FontWeight.bold,
              ),
            ),
            TextFormField(
              key: const Key('tenant'),
              onChanged: (value) {
                setState(() {
                  tenant = value;
                  handleChange();
                });
              },
              initialValue: tenant,
              decoration: const InputDecoration(
                hintText: 'Leave empty unless your admin gave you one',
              ),
            ),
            const SizedBox(height: 16),
            const Text(
              'Color Scheme:',
              style: TextStyle(
                fontSize: 18,
                fontWeight: FontWeight.bold,
              ),
            ),
            DropdownButton<ColorScheme>(
              value: selectedColorScheme,
              onChanged: (value) {
                setState(() {
                  selectedColorScheme = value!;
                });
                handleChange();
              },
              items: const [
                DropdownMenuItem<ColorScheme>(
                  value: ColorScheme.light(),
                  child: Text('Light'),
                ),
                DropdownMenuItem<ColorScheme>(
                  value: ColorScheme.dark(),
                  child: Text('Dark'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
