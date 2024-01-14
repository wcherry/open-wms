import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;
import 'dart:convert';

Future<http.Response> loginByPin() {
  return http.post(Uri.parse('http://localhost:8080/api/pin/login'), body: {
    "badgeCode": "86bd8d3a-ab7a-11ee-8d68-0242ac110002", 
    "badgePin": "1111", 
    "deviceId": "1111-2222-3333-4444"   
  });
}


Future<AuthResponse> loginByPinA() async {
  final response = await http.post(Uri.parse('http://localhost:8080/api/pin/login'), 
    headers: {
      "Content-Type": "application/json",
      "Accept": "application/json",
    },
    body: jsonEncode({
      "badgeCode": "86bd8d3a-ab7a-11ee-8d68-0242ac110002", 
      "badgePin": "1111", 
      "deviceId": "1111-2222-3333-4444"   
    }));

  if (response.statusCode == 200) {
    // If the server did return a 200 OK response,
    // then parse the JSON.
    AuthResponse auth = AuthResponse.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
    debugPrint('Authenticated User: ${auth.user?.username}');
    return auth;
  } else {
    // If the server did not return a 200 OK response,
    // then throw an exception.
    throw Exception('Failed to load Authenticated User');
  }}

class User {
  final int? id;
  final String? username;
  final String? password;
  final String emailAddress;
  final String role;
  final String firstName;
  final String lastName;
  final String createdAt;
  final String updatedAt;
  final int createdBy;
  final int updatedBy;
  final bool active;

  const User({
    required this.id,
    required this.username,
    this.password,
    required this.emailAddress,
    required this.role,
    required this.firstName,
    required this.lastName,
    required this.createdAt,
    required this.updatedAt,
    required this.createdBy,
    required this.updatedBy,
    required this.active,
  });

    factory User.fromJson(Map<String, dynamic> json) {
    return switch (json) {
      {
        'id': int id,
        'username': String username,
        'password': String? password,
        'emailAddress': String emailAddress,
        'role': String role,
        'firstName': String firstName,
        'lastName': String lastName,
        'createdAt': String createdAt,
        'updatedAt': String updatedAt,
        'createdBy': int createdBy,
        'updatedBy': int updatedBy,
        'active': bool active,
      } =>
        User(
          id: id,
          username: username,
          password: password,
          emailAddress: emailAddress,
          role: role,
          firstName: firstName,
          lastName: lastName,
          createdAt: createdAt,
          updatedAt: updatedAt,
          createdBy: createdBy,
          updatedBy: updatedBy,
          active: active,
        ),
      _ => throw const FormatException('Failed to parse user.'),
    };
  }
}

class AuthResponse {
    final String status;
    final String token;
    final User? user;

    const AuthResponse({
      required this.status,
      required this.token,
      this.user,
    });

  factory AuthResponse.fromJson(Map<String, dynamic> json) {
    return switch (json) {
      {
        'status': String status,
        'token': String token,
      } =>
        AuthResponse(
          status: status,
          token: token,
          user: User.fromJson(json['user']),
        ),
      _ => throw const FormatException('Failed to parse authenticated user.'),
    };
  }
}