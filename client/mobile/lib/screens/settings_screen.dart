import 'package:material_ui/material_ui.dart';
import 'package:mobile/settings_notification.dart';

class SettingsPanel extends StatefulWidget {
  const SettingsPanel({super.key});

  @override
  SettingsPanelState createState() => SettingsPanelState();
}

class SettingsPanelState extends State<SettingsPanel> {
  String ipAddress = 'http://192.168.1.28:8080';
  ColorScheme selectedColorScheme = const ColorScheme.light();

  void handleChange() {
    debugPrint('Sending IP Address: $ipAddress');

    SettingsNotification(ipAddress, selectedColorScheme).dispatch(context);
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
              'IP Address:',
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
                hintText: 'Enter IP Address',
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
