import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;
import 'dart:convert';

import 'package:mobile/model.dart';

class Service {
  var hostName = 'http://';
  var token = '';

  Future<AuthResponse> loginByPinA(String qrCode, String pin) async {
    final response = await http.post(Uri.parse('$hostName/api/pin/login'), 
      headers: {
        "Content-Type": "application/json",
        "Accept": "application/json",
      },
      body: jsonEncode({
        "badgeCode": qrCode, 
        "badgePin": pin, 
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
    }
  }

  Future<WorkerInfo> getMobileWorkerInfo() async {
    final response = await http.get(Uri.parse('$hostName/api/mobile/worker'), 
      headers: {
        "Content-Type": "application/json",
        "Accept": "application/json",
        "Cookie": "token=$token",
      },
    );

    if (response.statusCode == 200) {
      // If the server did return a 200 OK response,
      // then parse the JSON.
      WorkerInfo info = WorkerInfo.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
      // debugPrint('Authenticated User: ${auth.user?.username}');
      return info;
    } else {
      // If the server did not return a 200 OK response,
      // then throw an exception.
      throw Exception('Failed to load Authenticated User');
    }
  }

  // TODO: Clock In/Out

  // TODO: Get Next Task
}
