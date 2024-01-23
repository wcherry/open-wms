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

class WorkerInfo {
  final int userId;
  final String username;
  final String role;
  final String firstName;
  final String lastName;
  final String emailAddress;
  final bool isClockedIn;
  final DateTime? clockInTime;
  final DateTime? clockOutTime;
  final DateTime? shiftStartTime;
  final DateTime? shiftEndTime;
  // TODO: Shirt info


  const WorkerInfo({
    required this.userId,
    required this.username,
    required this.firstName,
    required this.lastName,
    required this.emailAddress,
    required this.role,
    required this.isClockedIn,
    required this.clockInTime,
    required this.clockOutTime,
    required this.shiftStartTime,
    required this.shiftEndTime,
  });

    factory WorkerInfo.fromJson(Map<String, dynamic> json) {
    return switch (json) {
      {
        'userId': int userId,
        'username': String username,
        'emailAddress': String emailAddress,
        'role': String role,
        'firstName': String firstName,
        'lastName': String lastName,
        'isClockedIn': bool isClockedIn,
        'clockInTime': DateTime clockInTime,
        'clockOutTime': DateTime clockOutTime,
        'shiftStartTime': DateTime shiftStartTime,
        'shiftEndTime': DateTime shiftEndTime,
      } =>
        WorkerInfo(
          userId: userId,
          username: username,
          firstName: firstName,
          lastName: lastName,
          emailAddress: emailAddress,
          role: role,
          isClockedIn: isClockedIn,
          clockInTime: clockInTime,
          clockOutTime: clockOutTime,
          shiftStartTime: shiftStartTime,
          shiftEndTime: shiftEndTime,
        ),
      _ => throw const FormatException('Failed to parse worker info.'),
    };
  }
}
