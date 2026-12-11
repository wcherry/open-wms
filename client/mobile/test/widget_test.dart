import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:mobile/device_settings.dart';
import 'package:mobile/main.dart';
import 'package:mobile/screens/settings_screen.dart';

void main() {
  testWidgets('App starts on the login screen', (WidgetTester tester) async {
    await tester.pumpWidget(OpenWmsApp(settings: DeviceSettings.inMemory()));
    await tester.pump();

    expect(find.byType(MaterialApp), findsOneWidget);
    expect(find.text('OpenWMS Mobile'), findsWidgets);
  });

  testWidgets('Settings shows the device id and the saved server address', (WidgetTester tester) async {
    final settings = DeviceSettings.inMemory(hostName: 'http://10.0.0.5:8080', deviceId: 'test-device-id');
    await tester.pumpWidget(MaterialApp(home: SettingsPanel(settings: settings)));

    expect(find.text('test-device-id'), findsOneWidget);
    expect(find.text('http://10.0.0.5:8080'), findsOneWidget);
  });
}
