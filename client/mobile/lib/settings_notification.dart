import 'package:material_ui/material_ui.dart';

class SettingsNotification extends Notification {
  final String hostname;
  final ColorScheme colorScheme;
  /// The organization (tenant); empty for the server's main one.
  final String tenant;
  SettingsNotification(this.hostname, this.colorScheme, [this.tenant = '']);
}