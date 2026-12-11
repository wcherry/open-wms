# Mobile State Management

App-wide state uses Flutter's `Notification` bubble-up pattern. No Provider/Riverpod/Bloc.

## Pattern

1. Create a Notification class for each concern:

```dart
class LoginNotification extends Notification {
  final String token;
  final User user;
  LoginNotification(this.user, this.token);
}
```

2. Dispatch from child widget:

```dart
LoginNotification(value.user, value.token).dispatch(context);
```

3. Handle in root `NotificationListener` (main.dart):

```dart
onNotification: (n) {
  if (n is LoginNotification) {
    setState(() { service.token = n.token; });
    return true;
  }
  return false;
}
```

Use this pattern for any new app-wide state change (auth, settings, selected warehouse, etc.). Each concern gets its own Notification class.
