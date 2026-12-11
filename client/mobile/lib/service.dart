import 'package:material_ui/material_ui.dart';
import 'package:http/http.dart' as http;
import 'dart:convert';

import 'package:mobile/device_settings.dart';
import 'package:mobile/model.dart';

class Service {
  Service(this.settings);

  /// The server address and this device's id, saved on the device.
  final DeviceSettings settings;
  var token = '';

  String get hostName => settings.hostName;

  Future<AuthResponse> loginByPinA(String qrCode, String pin) async {
    final response = await http.post(Uri.parse('$hostName/api/pin/login'), 
      headers: {
        "Content-Type": "application/json",
        "Accept": "application/json",
      },
      body: jsonEncode({
        "badgeCode": qrCode, 
        "badgePin": pin, 
        "deviceId": settings.deviceId,
      }));

    if (response.statusCode == 200) {
      // If the server did return a 200 OK response,
      // then parse the JSON.
      AuthResponse auth = AuthResponse.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
      debugPrint('Authenticated User: ${auth.user.username}');
      return auth;
    } else {
      // If the server did not return a 200 OK response,
      // then throw an exception.
      debugPrint('Failed to load Authenticated User ${response.body}');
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
      debugPrint('Worker Info: ${response.body}');
      WorkerInfo info = WorkerInfo.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
      return info;
    } else {
      throw Exception('Failed to load Authenticated User');
    }
  }

  Future<List<Shift>> getMobileWorkerShifts() async {
    final response = await http.get(Uri.parse('$hostName/api/mobile/worker/shifts'), 
      headers: {
        "Content-Type": "application/json",
        "Accept": "application/json",
        "Cookie": "token=$token",
      },
    );

    if (response.statusCode == 200) {
      debugPrint('Shifts: ${response.body}');
      List<dynamic> parsedListJson = jsonDecode(response.body);
      List<Shift> shifts = List<Shift>.from(parsedListJson.map<Shift>((dynamic i) => Shift.fromJson(i)));
      return shifts;
    } else {
      throw Exception('Failed to load Authenticated User');
    }
  }

  // TODO: Clock In/Out
  Future<WorkerInfo> clockInClockOut(String direction) async {
    final response = await http.put(Uri.parse('$hostName/api/mobile/worker/timecard/$direction'), 
      headers: {
        "Content-Type": "application/json",
        "Accept": "application/json",
        "Cookie": "token=$token",
      },
    );

    if (response.statusCode == 200) {
      debugPrint('Worker Info: ${response.body}');
      WorkerInfo info = WorkerInfo.fromJson(jsonDecode(response.body) as Map<String, dynamic>);
      return info;
    } else {
      throw Exception('Failed to load Authenticated User ${response.body}');
    }
  }

  // TODO: Get Next Task
}
