import 'package:flutter/material.dart';
import 'package:mobile/model.dart';

class LoginNotification extends Notification {
  final String token;
  final User user;
  LoginNotification(this.user, this.token);
}