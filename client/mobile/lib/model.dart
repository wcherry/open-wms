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
    final User user;

    const AuthResponse({
      required this.status,
      required this.token,
      required this.user,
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

class WorkerInfo {
  final int workerId;
  final int userId;
  final String username;
  final String role;
  final String firstName;
  final String lastName;
  final String emailAddress;
  final bool? isClockedIn;
  // final int nextOrCurrentShiftId;
  final DateTime? clockIn;
  final DateTime? clockOut;
  final DateTime? shiftStart;
  final DateTime? shiftEnd;
  // TODO: Shift info


  const WorkerInfo({
    required this.workerId,
    required this.userId,
    required this.username,
    required this.firstName,
    required this.lastName,
    required this.emailAddress,
    required this.role,
    this.isClockedIn,
    // required this.nextOrCurrentShiftId,
    this.clockIn,
    this.clockOut,
    this.shiftStart,
    this.shiftEnd,
  });

    factory WorkerInfo.fromJson(Map<String, dynamic> json) {
    return switch (json) {
      {
        'workerId': int workerId,
        'userId': int userId,
        'username': String username,
        'emailAddress': String emailAddress,
        'role': String role,
        'firstName': String firstName,
        'lastName': String lastName,
        // 'isClockedIn': bool isClockedIn,
        'clockIn': String? clockIn,
        'clockOut': String? clockOut,
        'shiftStart': String? shiftStart,
        'shiftEnd': String? shiftEnd,
      } =>
        WorkerInfo(
          workerId: workerId,
          userId: userId,
          username: username,
          firstName: firstName,
          lastName: lastName,
          emailAddress: emailAddress,
          role: role,
          isClockedIn: clockIn != null && clockOut == null,
          clockIn: clockIn != null ? DateTime.parse(clockIn) : null, // "2024-01-25T06:00:00Z
          clockOut: clockOut != null ? DateTime.parse(clockOut) : null,
          shiftStart: shiftStart != null ? DateTime.parse(shiftStart) : null,
          shiftEnd: shiftEnd != null ? DateTime.parse(shiftEnd) : null,
        ),
      _ => throw const FormatException('Failed to parse worker info.'),
    };
  }
}

class Shift {
    final int id;
    final int warehouseId;
    final int shiftNumber;
    final DateTime startTime;
    final DateTime endTime;
    final DateTime createdAt;
    final DateTime updatedAt;
    final int createdBy;
    final int updatedBy;
    final bool active;

    const Shift({
      required this.id,
      required this.warehouseId,
      required this.shiftNumber,
      required this.startTime,
      required this.endTime,
      required this.createdAt,
      required this.updatedAt,
      required this.createdBy,
      required this.updatedBy,
      required this.active,
    });

    factory Shift.fromJson(Map<String, dynamic> json) {
      return switch (json) {
        {
          'id': int id,
          'warehouseId': int warehouseId,
          'shiftNumber': int shiftNumber,
          'startTime': String startTime,
          'endTime': String endTime,
          'createdAt': String createdAt,
          'updatedAt': String updatedAt,
          'createdBy': int createdBy,
          'updatedBy': int updatedBy,
          'active': bool active,
        } =>
          Shift(
            id: id,
            warehouseId: warehouseId,
            shiftNumber: shiftNumber,
            startTime: DateTime.parse(startTime),
            endTime: DateTime.parse(endTime),
            createdAt: DateTime.parse(createdAt),
            updatedAt: DateTime.parse(updatedAt),
            createdBy: createdBy,
            updatedBy: updatedBy,
            active: active,
          ),
        _ => throw const FormatException('Failed to parse shift.'),
      };
    }
}

