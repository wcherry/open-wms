import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'package:mobile/device_settings.dart';

void main() {
  setUp(() => SharedPreferences.setMockInitialValues({}));

  test('the device id is created once and kept', () async {
    final first = await DeviceSettings.load();
    final second = await DeviceSettings.load();

    expect(first.deviceId, matches(RegExp(r'^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')));
    expect(second.deviceId, first.deviceId);
    expect(first.deviceId, isNot('1111-2222-3333-4444'));
  });

  test('each install gets a different device id', () {
    expect(DeviceSettings.newDeviceId(), isNot(DeviceSettings.newDeviceId()));
  });

  test('the server address is saved', () async {
    final settings = await DeviceSettings.load();
    expect(settings.hostName, DeviceSettings.defaultHostName);

    await settings.saveHostName(' http://192.168.1.50:8080 ');

    final reloaded = await DeviceSettings.load();
    expect(reloaded.hostName, 'http://192.168.1.50:8080');
  });
}
