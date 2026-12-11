import 'package:material_ui/material_ui.dart';

class SettingsNotification extends Notification {
  final String hostname;
  final ColorScheme colorScheme;
  SettingsNotification(this.hostname, this.colorScheme);
}