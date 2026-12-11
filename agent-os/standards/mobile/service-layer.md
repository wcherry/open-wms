# Mobile Service Layer

All HTTP calls live in `service.dart`. No HTTP requests in screen widgets.

```dart
class Service {
  var hostName = 'http://192.168.1.28:8080';  // override via SettingsPanel
  var token = '';

  Future<WorkerInfo> getMobileWorkerInfo() async {
    final response = await http.get(
      Uri.parse('$hostName/api/mobile/worker'),
      headers: {
        "Content-Type": "application/json",
        "Cookie": "token=$token",  // token sent as Cookie header
      },
    );
  }
}
```

- Token stored as `service.token` and sent as `Cookie: token=<JWT>` on all authenticated requests
- Hostname configurable via SettingsPanel (stored in Service instance)
- `deviceId` is currently hardcoded `"1111-2222-3333-4444"` — tech debt, should use real device ID
