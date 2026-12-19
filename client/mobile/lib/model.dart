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
  /// The warehouse the worker usually works in (where issues they report are filed).
  final int? defaultWarehouseId;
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
    this.defaultWarehouseId,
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
          defaultWarehouseId: json['defaultWarehouseId'] as int?,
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


/// What the floor does next with a scanned pallet.
enum PalletStep { receive, putaway, crossDock, none }

class PalletLot {
  final int id;
  final String sku;
  final int itemQty;
  final String status;

  /// Why the lot is on hold, if it is (design.md §16.4)
  final List<String> holds;

  const PalletLot({required this.id, required this.sku, required this.itemQty, required this.status, this.holds = const []});

  factory PalletLot.fromJson(Map<String, dynamic> json) => PalletLot(
        id: json['id'] as int,
        sku: json['sku'] as String,
        itemQty: (json['itemQty'] as num).toInt(),
        status: json['status'] as String,
        holds: [for (final h in (json['holds'] ?? []) as List<dynamic>) h as String],
      );
}

/// What arrived of one expected lot (design.md §19.2): good units, damaged units and why.
class LotCount {
  final int lotId;
  final int received;
  final int damaged;
  final String? damageReason;
  final String? note;

  const LotCount({required this.lotId, required this.received, this.damaged = 0, this.damageReason, this.note});

  Map<String, dynamic> toJson() => {
        'lotId': lotId,
        'qtyReceived': received,
        'qtyDamaged': damaged,
        if (damageReason != null && damageReason!.trim().isNotEmpty) 'damageReason': damageReason!.trim(),
        if (note != null && note!.trim().isNotEmpty) 'note': note!.trim(),
      };
}

/// A storage location: a putaway suggestion, or where a pallet is.
class StorageLocation {
  final int id;
  final String name;
  final String scanCode;
  final String? region;
  final int? capacity;
  final int? occupied;
  final double? temperature;

  const StorageLocation({required this.id, required this.name, required this.scanCode, this.region, this.capacity, this.occupied, this.temperature});

  factory StorageLocation.fromJson(Map<String, dynamic> json) => StorageLocation(
        id: json['id'] as int,
        name: json['name'] as String,
        scanCode: (json['scanCode'] ?? '') as String,
        region: json['storageRegion'] as String?,
        capacity: (json['capacity'] as num?)?.toInt(),
        occupied: (json['occupied'] as num?)?.toInt(),
        temperature: (json['temperature'] as num?)?.toDouble(),
      );
}

/// A pallet found by its scan code, with its load and what to do next.
class ScannedPallet {
  final int id;
  final String scanCode;
  final int loadId;
  final String loadType;
  final String loadStatus;
  final PalletStep nextStep;
  final List<PalletLot> lots;
  final StorageLocation? storage;

  /// For [PalletStep.crossDock] (design.md §17.8): what to do, the lane, and how much stays for putaway.
  final String? crossDockSummary;
  final StorageLocation? crossDockLane;
  final int crossDockRemainder;

  /// When stock on it is held: e.g. "QC hold: take it to quarantine" (design.md §16.4).
  final String? holdNote;

  const ScannedPallet({
    required this.id,
    required this.scanCode,
    required this.loadId,
    required this.loadType,
    required this.loadStatus,
    required this.nextStep,
    required this.lots,
    this.storage,
    this.crossDockSummary,
    this.crossDockLane,
    this.crossDockRemainder = 0,
    this.holdNote,
  });

  factory ScannedPallet.fromJson(Map<String, dynamic> json) => ScannedPallet(
        id: json['id'] as int,
        scanCode: json['scanCode'] as String,
        loadId: json['loadId'] as int,
        loadType: json['loadType'] as String,
        loadStatus: json['loadStatus'] as String,
        nextStep: switch (json['nextStep']) {
          'RECEIVE' => PalletStep.receive,
          'PUTAWAY' => PalletStep.putaway,
          'CROSS_DOCK' => PalletStep.crossDock,
          _ => PalletStep.none,
        },
        lots: ((json['lots'] ?? []) as List<dynamic>).map((l) => PalletLot.fromJson(l as Map<String, dynamic>)).toList(),
        storage: json['storage'] == null ? null : StorageLocation.fromJson(json['storage'] as Map<String, dynamic>),
        crossDockSummary: (json['crossDock'] as Map<String, dynamic>?)?['summary'] as String?,
        crossDockLane: json['crossDock'] == null ? null : StorageLocation.fromJson((json['crossDock'] as Map<String, dynamic>)['lane'] as Map<String, dynamic>),
        crossDockRemainder: (((json['crossDock'] as Map<String, dynamic>?)?['remainder'] ?? 0) as num).toInt(),
        holdNote: json['holdNote'] as String?,
      );
}

/// An entry in the user's notification feed: a newly raised exception (design.md §14.3).
class AppNotification {
  final int id;
  final int exceptionId;
  final int warehouseId;

  /// 0 = error, 1 = warning
  final int level;
  final int code;
  final String message;
  final DateTime? readAt;
  final DateTime? createdAt;

  const AppNotification({required this.id, required this.exceptionId, required this.warehouseId, required this.level, required this.code, required this.message, this.readAt, this.createdAt});

  bool get isError => level == 0;
  bool get isRead => readAt != null;

  factory AppNotification.fromJson(Map<String, dynamic> json) => AppNotification(
        id: json['id'] as int,
        exceptionId: (json['exceptionId'] as num?)?.toInt() ?? 0,
        warehouseId: (json['warehouseId'] as num?)?.toInt() ?? 0,
        level: (json['level'] as num?)?.toInt() ?? 1,
        code: (json['code'] as num?)?.toInt() ?? 0,
        message: (json['message'] ?? '') as String,
        readAt: json['readAt'] == null ? null : DateTime.parse(json['readAt'] as String),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
      );
}

/// The latest notifications and how many are unread.
class NotificationFeed {
  final int unread;
  final List<AppNotification> items;

  const NotificationFeed({required this.unread, required this.items});

  factory NotificationFeed.fromJson(Map<String, dynamic> json) => NotificationFeed(
        unread: (json['unread'] as num?)?.toInt() ?? 0,
        items: ((json['items'] as List<dynamic>?) ?? []).map((it) => AppNotification.fromJson(it as Map<String, dynamic>)).toList(),
      );
}
