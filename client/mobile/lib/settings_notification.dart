import 'package:flutter/material.dart';

class SettingsNotification extends Notification {
  final String hostname;
  final ColorScheme colorScheme;
  SettingsNotification(this.hostname, this.colorScheme);
}