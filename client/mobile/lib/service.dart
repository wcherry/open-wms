import 'package:material_ui/material_ui.dart';
import 'package:http/http.dart' as http;
import 'dart:convert';
import 'dart:typed_data';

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

  Map<String, String> get _headers => {
        "Content-Type": "application/json",
        "Accept": "application/json",
        "Cookie": "token=$token",
      };

  /// The decoded body of a successful response; otherwise throws an ApiException with the
  /// server's message.
  dynamic _decode(http.Response response) {
    final body = response.body.isEmpty ? null : jsonDecode(response.body);
    if (response.statusCode >= 200 && response.statusCode < 300) return body;
    final message = body is Map<String, dynamic> && body['message'] is String ? body['message'] as String : 'Request failed (${response.statusCode})';
    throw ApiException(response.statusCode, message);
  }

  /// Finds a pallet by its scan code.
  Future<ScannedPallet> scanPallet(String scanCode) async {
    final response = await http.get(Uri.parse('$hostName/api/pallets/scan/${Uri.encodeComponent(scanCode)}'), headers: _headers);
    return ScannedPallet.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Receives a pallet of an inbound load; returns the server's message.
  Future<String> receivePallet(int loadId, int palletId) async {
    final response = await http.put(Uri.parse('$hostName/api/loads/$loadId/receive/$palletId'), headers: _headers);
    return (_decode(response) as Map<String, dynamic>)['message'] as String;
  }

  /// Where to put a received pallet.
  Future<StorageLocation> getPutaway(int palletId) async {
    final response = await http.get(Uri.parse('$hostName/api/pallets/$palletId/putaway'), headers: _headers);
    return StorageLocation.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Stores a pallet in the location with this scan code.
  Future<StorageLocation> putAway(int palletId, String storageScanCode) async {
    final response = await http.put(Uri.parse('$hostName/api/pallets/$palletId/putaway'),
        headers: _headers, body: jsonEncode({"storageScanCode": storageScanCode}));
    return StorageLocation.fromJson((_decode(response) as Map<String, dynamic>)['storage'] as Map<String, dynamic>);
  }

  /// Reports a maintenance issue; returns its id.
  Future<int> createMaintenanceIssue({required int warehouseId, required String issueType, required String priority, required String description}) async {
    final response = await http.post(Uri.parse('$hostName/api/maintenance'),
        headers: _headers,
        body: jsonEncode({"warehouseId": warehouseId, "issueType": issueType, "priority": priority, "description": description}));
    return (_decode(response) as Map<String, dynamic>)['id'] as int;
  }

  /// Attaches a photo (JPEG, PNG or WebP) to a maintenance issue.
  Future<void> uploadPhoto(int issueId, Uint8List bytes, String contentType) async {
    final response = await http.put(Uri.parse('$hostName/api/maintenance/$issueId/photo'),
        headers: {..._headers, "Content-Type": contentType}, body: bytes);
    _decode(response);
  }

  /// The user's notification feed: new exceptions from their subscriptions.
  Future<NotificationFeed> getNotifications({bool unreadOnly = false}) async {
    final response = await http.get(Uri.parse('$hostName/api/notifications${unreadOnly ? '?unreadOnly=true' : ''}'), headers: _headers);
    return NotificationFeed.fromJson(_decode(response) as Map<String, dynamic>);
  }

  /// Marks one notification read.
  Future<void> markNotificationRead(int id) async {
    _decode(await http.put(Uri.parse('$hostName/api/notifications/$id/read'), headers: _headers));
  }
}

/// A failed API call, with the server's message.
class ApiException implements Exception {
  ApiException(this.statusCode, this.message);

  final int statusCode;
  final String message;

  @override
  String toString() => message;
}
