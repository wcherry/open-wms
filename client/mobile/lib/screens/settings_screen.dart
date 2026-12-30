import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mobile/device_settings.dart';
import 'package:mobile/settings_notification.dart';
import 'package:mobile/api_models.dart' show PushPreferences, PushSettings;
import 'package:mobile/service.dart';

class SettingsPanel extends StatefulWidget {
  const SettingsPanel({super.key, required this.settings, this.service});

  final DeviceSettings settings;
  /// Set when signed in: shows what is pushed to this phone (design.md §24.5).
  final Service? service;

  @override
  SettingsPanelState createState() => SettingsPanelState();
}

class SettingsPanelState extends State<SettingsPanel> {
  late String ipAddress = widget.settings.hostName;
  late String tenant = widget.settings.tenant;
  ColorScheme selectedColorScheme = const ColorScheme.light();
  PushSettings? push;
  String? pushError;

  @override
  void initState() {
    super.initState();
    widget.service?.getPushSettings().then((s) {
      if (mounted) setState(() => push = s);
    }).catchError((Object e) {
      if (mounted) setState(() => pushError = 'Push settings unavailable: $e');
    });
  }

  Future<void> _setPush(PushPreferences preferences) async {
    final previous = push;
    setState(() => push = PushSettings(enabled: push!.enabled, preferences: preferences));
    try {
      final saved = await widget.service!.setPushPreferences(preferences);
      if (mounted) setState(() => push = saved);
    } catch (e) {
      if (mounted) setState(() { push = previous; pushError = 'Couldn\'t save: $e'; });
    }
  }

  List<Widget> _pushSection() {
    final p = push;
    if (widget.service == null || (p == null && pushError == null)) return const [];
    return [
      const SizedBox(height: 16),
      const Text('Phone notifications:', style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold)),
      if (pushError != null) Text(pushError!, key: const Key('pushError')),
      if (p != null && !p.enabled) const Text('This server doesn\'t send push notifications; check the Notifications screen.', key: Key('pushOff')),
      if (p != null && p.enabled) ...[
        SwitchListTile(
          key: const Key('pushExceptions'),
          title: const Text('Errors I subscribe to'),
          value: p.preferences.exceptions,
          onChanged: (v) => _setPush(PushPreferences(exceptions: v, tasks: p.preferences.tasks, printJobs: p.preferences.printJobs)),
        ),
        SwitchListTile(
          key: const Key('pushTasks'),
          title: const Text('Tasks assigned to me'),
          value: p.preferences.tasks,
          onChanged: (v) => _setPush(PushPreferences(exceptions: p.preferences.exceptions, tasks: v, printJobs: p.preferences.printJobs)),
        ),
        SwitchListTile(
          key: const Key('pushPrintJobs'),
          title: const Text('My print jobs failing'),
          value: p.preferences.printJobs,
          onChanged: (v) => _setPush(PushPreferences(exceptions: p.preferences.exceptions, tasks: p.preferences.tasks, printJobs: v)),
        ),
      ],
    ];
  }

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
      body: SingleChildScrollView(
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
            ..._pushSection(),
          ],
        ),
      ),
    );
  }
}
