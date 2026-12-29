import 'package:material_ui/material_ui.dart';
import 'package:mobile/api_models.dart' show User;

class LoginNotification extends Notification {
  final String token;
  final User user;
  LoginNotification(this.user, this.token);
}