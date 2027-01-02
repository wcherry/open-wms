// Generated from the OpenAPI document by `cargo run -- --generate-clients` (src/codegen.rs). Do not edit.
// ignore_for_file: constant_identifier_names, non_constant_identifier_names

/// The ABC report (design.md §20.1).
class AbcReport {
  /// Class changes made by the last run, and by hand since
  final List<ClassChange> changes;
  final List<ClassSummary> classes;
  /// When the classes were last computed; null before the first run
  final String? computedAt;
  final List<ParetoPoint> pareto;
  final AbcSettings settings;
  final int warehouseId;

  const AbcReport({
    required this.changes,
    required this.classes,
    this.computedAt,
    required this.pareto,
    required this.settings,
    required this.warehouseId,
  });

  factory AbcReport.fromJson(Map<String, dynamic> json) => AbcReport(
        changes: (json['changes'] as List<dynamic>).map((e) => ClassChange.fromJson(e as Map<String, dynamic>)).toList(),
        classes: (json['classes'] as List<dynamic>).map((e) => ClassSummary.fromJson(e as Map<String, dynamic>)).toList(),
        computedAt: json['computedAt'] == null ? null : json['computedAt'] as String,
        pareto: (json['pareto'] as List<dynamic>).map((e) => ParetoPoint.fromJson(e as Map<String, dynamic>)).toList(),
        settings: AbcSettings.fromJson(json['settings'] as Map<String, dynamic>),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'changes': changes.map((e) => e.toJson()).toList(),
        'classes': classes.map((e) => e.toJson()).toList(),
        if (computedAt != null) 'computedAt': computedAt,
        'pareto': pareto.map((e) => e.toJson()).toList(),
        'settings': settings.toJson(),
        'warehouseId': warehouseId,
      };
}

/// The warehouse's ABC settings.
class AbcSettings {
  final double aPct;
  final double bPct;
  /// PICK_LINES, UNITS or VALUE
  final String basis;
  final int windowDays;

  const AbcSettings({
    required this.aPct,
    required this.bPct,
    required this.basis,
    required this.windowDays,
  });

  factory AbcSettings.fromJson(Map<String, dynamic> json) => AbcSettings(
        aPct: (json['aPct'] as num).toDouble(),
        bPct: (json['bPct'] as num).toDouble(),
        basis: json['basis'] as String,
        windowDays: (json['windowDays'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'aPct': aPct,
        'bPct': bPct,
        'basis': basis,
        'windowDays': windowDays,
      };
}

class AcceptDto {
  final String password;
  final String token;

  const AcceptDto({
    required this.password,
    required this.token,
  });

  factory AcceptDto.fromJson(Map<String, dynamic> json) => AcceptDto(
        password: json['password'] as String,
        token: json['token'] as String,
      );

  Map<String, dynamic> toJson() => {
        'password': password,
        'token': token,
      };
}

class Accepted {
  /// Sign in with this
  final String username;

  const Accepted({
    required this.username,
  });

  factory Accepted.fromJson(Map<String, dynamic> json) => Accepted(
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        'username': username,
      };
}

/// Address and contact information for a customer/vendor and/or warehouse
class Address {
  final bool? active;
  final String city;
  final String? contactEmail;
  final String? contactFax;
  final String? contactName;
  final String? contactPhone;
  final String? contactUrl;
  final String country;
  final DateTime? createdAt;
  final int? createdBy;
  final int? id;
  final double? latitude;
  final double? longitude;
  final String postalCode;
  final String? region;
  final String state;
  final String street1;
  final String? street2;
  final DateTime? updatedAt;
  final int? updatedBy;

  const Address({
    this.active,
    required this.city,
    this.contactEmail,
    this.contactFax,
    this.contactName,
    this.contactPhone,
    this.contactUrl,
    required this.country,
    this.createdAt,
    this.createdBy,
    this.id,
    this.latitude,
    this.longitude,
    required this.postalCode,
    this.region,
    required this.state,
    required this.street1,
    this.street2,
    this.updatedAt,
    this.updatedBy,
  });

  factory Address.fromJson(Map<String, dynamic> json) => Address(
        active: json['active'] == null ? null : json['active'] as bool,
        city: json['city'] as String,
        contactEmail: json['contactEmail'] == null ? null : json['contactEmail'] as String,
        contactFax: json['contactFax'] == null ? null : json['contactFax'] as String,
        contactName: json['contactName'] == null ? null : json['contactName'] as String,
        contactPhone: json['contactPhone'] == null ? null : json['contactPhone'] as String,
        contactUrl: json['contactUrl'] == null ? null : json['contactUrl'] as String,
        country: json['country'] as String,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        latitude: json['latitude'] == null ? null : (json['latitude'] as num).toDouble(),
        longitude: json['longitude'] == null ? null : (json['longitude'] as num).toDouble(),
        postalCode: json['postalCode'] as String,
        region: json['region'] == null ? null : json['region'] as String,
        state: json['state'] as String,
        street1: json['street1'] as String,
        street2: json['street2'] == null ? null : json['street2'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        'city': city,
        if (contactEmail != null) 'contactEmail': contactEmail,
        if (contactFax != null) 'contactFax': contactFax,
        if (contactName != null) 'contactName': contactName,
        if (contactPhone != null) 'contactPhone': contactPhone,
        if (contactUrl != null) 'contactUrl': contactUrl,
        'country': country,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        if (id != null) 'id': id,
        if (latitude != null) 'latitude': latitude,
        if (longitude != null) 'longitude': longitude,
        'postalCode': postalCode,
        if (region != null) 'region': region,
        'state': state,
        'street1': street1,
        if (street2 != null) 'street2': street2,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
      };
}

/// What address validation found.
class AddressCheck {
  /// Why not, or what was corrected
  final List<String> messages;
  final ParcelAddress? suggested;
  /// The carrier can deliver to it
  final bool verified;

  const AddressCheck({
    required this.messages,
    this.suggested,
    required this.verified,
  });

  factory AddressCheck.fromJson(Map<String, dynamic> json) => AddressCheck(
        messages: (json['messages'] as List<dynamic>).map((e) => e as String).toList(),
        suggested: json['suggested'] == null ? null : ParcelAddress.fromJson(json['suggested'] as Map<String, dynamic>),
        verified: json['verified'] as bool,
      );

  Map<String, dynamic> toJson() => {
        'messages': messages,
        if (suggested != null) 'suggested': suggested?.toJson(),
        'verified': verified,
      };
}

/// Address and contact information for a customer/vendor and/or warehouse
class AddressDto {
  final bool? active;
  final String city;
  final String? contactEmail;
  final String? contactFax;
  final String? contactName;
  final String? contactPhone;
  final String? contactUrl;
  final String country;
  final DateTime? createdAt;
  final int? createdBy;
  final int? id;
  final double? latitude;
  final double? longitude;
  final String postalCode;
  final String? region;
  final String state;
  final String street1;
  final String? street2;
  final DateTime? updatedAt;
  final int? updatedBy;

  const AddressDto({
    this.active,
    required this.city,
    this.contactEmail,
    this.contactFax,
    this.contactName,
    this.contactPhone,
    this.contactUrl,
    required this.country,
    this.createdAt,
    this.createdBy,
    this.id,
    this.latitude,
    this.longitude,
    required this.postalCode,
    this.region,
    required this.state,
    required this.street1,
    this.street2,
    this.updatedAt,
    this.updatedBy,
  });

  factory AddressDto.fromJson(Map<String, dynamic> json) => AddressDto(
        active: json['active'] == null ? null : json['active'] as bool,
        city: json['city'] as String,
        contactEmail: json['contactEmail'] == null ? null : json['contactEmail'] as String,
        contactFax: json['contactFax'] == null ? null : json['contactFax'] as String,
        contactName: json['contactName'] == null ? null : json['contactName'] as String,
        contactPhone: json['contactPhone'] == null ? null : json['contactPhone'] as String,
        contactUrl: json['contactUrl'] == null ? null : json['contactUrl'] as String,
        country: json['country'] as String,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        latitude: json['latitude'] == null ? null : (json['latitude'] as num).toDouble(),
        longitude: json['longitude'] == null ? null : (json['longitude'] as num).toDouble(),
        postalCode: json['postalCode'] as String,
        region: json['region'] == null ? null : json['region'] as String,
        state: json['state'] as String,
        street1: json['street1'] as String,
        street2: json['street2'] == null ? null : json['street2'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        'city': city,
        if (contactEmail != null) 'contactEmail': contactEmail,
        if (contactFax != null) 'contactFax': contactFax,
        if (contactName != null) 'contactName': contactName,
        if (contactPhone != null) 'contactPhone': contactPhone,
        if (contactUrl != null) 'contactUrl': contactUrl,
        'country': country,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        if (id != null) 'id': id,
        if (latitude != null) 'latitude': latitude,
        if (longitude != null) 'longitude': longitude,
        'postalCode': postalCode,
        if (region != null) 'region': region,
        'state': state,
        'street1': street1,
        if (street2 != null) 'street2': street2,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
      };
}

class Adjustment {
  final DateTime? createdAt;
  final DateTime? decidedAt;
  final String? decidedByName;
  final String? decisionNote;
  final bool hasPhoto;
  final int id;
  final String? itemName;
  final int lotId;
  final String? lotScanCode;
  final String? note;
  final DateTime? postedAt;
  /// Once posted
  final int? qtyAfter;
  /// Base units
  final int qtyBefore;
  final int qtyDelta;
  final String reasonCode;
  final int? refId;
  /// CYCLE_COUNT or EXCEPTION, when it came from a count or a disposal
  final String? refType;
  final int requestedBy;
  final String? requestedByName;
  /// The serials named for it; once posted, those it added or removed (design.md §16.8)
  final List<String> serials;
  final String sku;
  /// PENDING_APPROVAL, POSTED or REJECTED
  final String status;
  final int? storageId;
  final String? storageName;
  final double? unitCost;
  /// |qtyDelta| × unit cost
  final double? value;
  final int warehouseId;

  const Adjustment({
    this.createdAt,
    this.decidedAt,
    this.decidedByName,
    this.decisionNote,
    required this.hasPhoto,
    required this.id,
    this.itemName,
    required this.lotId,
    this.lotScanCode,
    this.note,
    this.postedAt,
    this.qtyAfter,
    required this.qtyBefore,
    required this.qtyDelta,
    required this.reasonCode,
    this.refId,
    this.refType,
    required this.requestedBy,
    this.requestedByName,
    required this.serials,
    required this.sku,
    required this.status,
    this.storageId,
    this.storageName,
    this.unitCost,
    this.value,
    required this.warehouseId,
  });

  factory Adjustment.fromJson(Map<String, dynamic> json) => Adjustment(
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        decidedAt: json['decidedAt'] == null ? null : DateTime.parse(json['decidedAt'] as String),
        decidedByName: json['decidedByName'] == null ? null : json['decidedByName'] as String,
        decisionNote: json['decisionNote'] == null ? null : json['decisionNote'] as String,
        hasPhoto: json['hasPhoto'] as bool,
        id: (json['id'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lotId: (json['lotId'] as num).toInt(),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        note: json['note'] == null ? null : json['note'] as String,
        postedAt: json['postedAt'] == null ? null : DateTime.parse(json['postedAt'] as String),
        qtyAfter: json['qtyAfter'] == null ? null : (json['qtyAfter'] as num).toInt(),
        qtyBefore: (json['qtyBefore'] as num).toInt(),
        qtyDelta: (json['qtyDelta'] as num).toInt(),
        reasonCode: json['reasonCode'] as String,
        refId: json['refId'] == null ? null : (json['refId'] as num).toInt(),
        refType: json['refType'] == null ? null : json['refType'] as String,
        requestedBy: (json['requestedBy'] as num).toInt(),
        requestedByName: json['requestedByName'] == null ? null : json['requestedByName'] as String,
        serials: (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        sku: json['sku'] as String,
        status: json['status'] as String,
        storageId: json['storageId'] == null ? null : (json['storageId'] as num).toInt(),
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
        unitCost: json['unitCost'] == null ? null : (json['unitCost'] as num).toDouble(),
        value: json['value'] == null ? null : (json['value'] as num).toDouble(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (decidedAt != null) 'decidedAt': decidedAt?.toUtc().toIso8601String(),
        if (decidedByName != null) 'decidedByName': decidedByName,
        if (decisionNote != null) 'decisionNote': decisionNote,
        'hasPhoto': hasPhoto,
        'id': id,
        if (itemName != null) 'itemName': itemName,
        'lotId': lotId,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        if (note != null) 'note': note,
        if (postedAt != null) 'postedAt': postedAt?.toUtc().toIso8601String(),
        if (qtyAfter != null) 'qtyAfter': qtyAfter,
        'qtyBefore': qtyBefore,
        'qtyDelta': qtyDelta,
        'reasonCode': reasonCode,
        if (refId != null) 'refId': refId,
        if (refType != null) 'refType': refType,
        'requestedBy': requestedBy,
        if (requestedByName != null) 'requestedByName': requestedByName,
        'serials': serials,
        'sku': sku,
        'status': status,
        if (storageId != null) 'storageId': storageId,
        if (storageName != null) 'storageName': storageName,
        if (unitCost != null) 'unitCost': unitCost,
        if (value != null) 'value': value,
        'warehouseId': warehouseId,
      };
}

class AdjustmentDto {
  final int lotId;
  final String? note;
  /// Base units: positive adds stock, negative removes it
  final int qtyDelta;
  final String reasonCode;
  /// For items tracked by serial from receipt (FULL): the units added or removed. Not needed
  /// when the whole lot is removed.
  final List<String>? serials;

  const AdjustmentDto({
    required this.lotId,
    this.note,
    required this.qtyDelta,
    required this.reasonCode,
    this.serials,
  });

  factory AdjustmentDto.fromJson(Map<String, dynamic> json) => AdjustmentDto(
        lotId: (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        qtyDelta: (json['qtyDelta'] as num).toInt(),
        reasonCode: json['reasonCode'] as String,
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
      );

  Map<String, dynamic> toJson() => {
        'lotId': lotId,
        if (note != null) 'note': note,
        'qtyDelta': qtyDelta,
        'reasonCode': reasonCode,
        if (serials != null) 'serials': serials,
      };
}

class AdjustmentReason {
  final bool? active;
  final String code;
  final String description;
  /// IN (gains only), OUT (losses only) or BOTH
  final String direction;
  /// Every adjustment with this reason waits for approval
  final bool? requiresApproval;

  const AdjustmentReason({
    this.active,
    required this.code,
    required this.description,
    required this.direction,
    this.requiresApproval,
  });

  factory AdjustmentReason.fromJson(Map<String, dynamic> json) => AdjustmentReason(
        active: json['active'] == null ? null : json['active'] as bool,
        code: json['code'] as String,
        description: json['description'] as String,
        direction: json['direction'] as String,
        requiresApproval: json['requiresApproval'] == null ? null : json['requiresApproval'] as bool,
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        'code': code,
        'description': description,
        'direction': direction,
        if (requiresApproval != null) 'requiresApproval': requiresApproval,
      };
}

/// Posted adjustments in a period, by reason, SKU and person.
class AdjustmentReportRow {
  final int adjustments;
  final String? itemName;
  final int netUnits;
  /// Net units × unit cost; null when the item has no cost
  final double? netValue;
  final String reasonCode;
  final String sku;
  final int unitsIn;
  final int unitsOut;
  final String? userName;

  const AdjustmentReportRow({
    required this.adjustments,
    this.itemName,
    required this.netUnits,
    this.netValue,
    required this.reasonCode,
    required this.sku,
    required this.unitsIn,
    required this.unitsOut,
    this.userName,
  });

  factory AdjustmentReportRow.fromJson(Map<String, dynamic> json) => AdjustmentReportRow(
        adjustments: (json['adjustments'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        netUnits: (json['netUnits'] as num).toInt(),
        netValue: json['netValue'] == null ? null : (json['netValue'] as num).toDouble(),
        reasonCode: json['reasonCode'] as String,
        sku: json['sku'] as String,
        unitsIn: (json['unitsIn'] as num).toInt(),
        unitsOut: (json['unitsOut'] as num).toInt(),
        userName: json['userName'] == null ? null : json['userName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'adjustments': adjustments,
        if (itemName != null) 'itemName': itemName,
        'netUnits': netUnits,
        if (netValue != null) 'netValue': netValue,
        'reasonCode': reasonCode,
        'sku': sku,
        'unitsIn': unitsIn,
        'unitsOut': unitsOut,
        if (userName != null) 'userName': userName,
      };
}

class Allocation {
  /// Picks made by this allocation
  final List<Pick> picks;
  /// Lines that couldn't be fully allocated
  final List<Shortage> shortages;

  const Allocation({
    required this.picks,
    required this.shortages,
  });

  factory Allocation.fromJson(Map<String, dynamic> json) => Allocation(
        picks: (json['picks'] as List<dynamic>).map((e) => Pick.fromJson(e as Map<String, dynamic>)).toList(),
        shortages: (json['shortages'] as List<dynamic>).map((e) => Shortage.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'picks': picks.map((e) => e.toJson()).toList(),
        'shortages': shortages.map((e) => e.toJson()).toList(),
      };
}

class ApiKey {
  final DateTime? createdAt;
  final int createdBy;
  final int id;
  /// The first characters of the key, to tell keys apart
  final String keyPrefix;
  final DateTime? lastUsedAt;
  final String name;
  final String role;

  const ApiKey({
    this.createdAt,
    required this.createdBy,
    required this.id,
    required this.keyPrefix,
    this.lastUsedAt,
    required this.name,
    required this.role,
  });

  factory ApiKey.fromJson(Map<String, dynamic> json) => ApiKey(
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: (json['createdBy'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        keyPrefix: json['keyPrefix'] as String,
        lastUsedAt: json['lastUsedAt'] == null ? null : DateTime.parse(json['lastUsedAt'] as String),
        name: json['name'] as String,
        role: json['role'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        'createdBy': createdBy,
        'id': id,
        'keyPrefix': keyPrefix,
        if (lastUsedAt != null) 'lastUsedAt': lastUsedAt?.toUtc().toIso8601String(),
        'name': name,
        'role': role,
      };
}

class ApiKeyDto {
  final String name;
  final String role;

  const ApiKeyDto({
    required this.name,
    required this.role,
  });

  factory ApiKeyDto.fromJson(Map<String, dynamic> json) => ApiKeyDto(
        name: json['name'] as String,
        role: json['role'] as String,
      );

  Map<String, dynamic> toJson() => {
        'name': name,
        'role': role,
      };
}

class ApplyDto {
  /// The moves accepted; the rest are rejected. Accepting one of a swap pair accepts both.
  final List<int> moveIds;

  const ApplyDto({
    required this.moveIds,
  });

  factory ApplyDto.fromJson(Map<String, dynamic> json) => ApplyDto(
        moveIds: (json['moveIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
      );

  Map<String, dynamic> toJson() => {
        'moveIds': moveIds,
      };
}

class Appointment {
  /// EARLY, ON_TIME or LATE, once arrived
  final String? arrival;
  /// Minutes after the start the truck arrived (negative: early)
  final int? arrivalMinutes;
  final DateTime? arrivedAt;
  final int bookedBy;
  /// Booked in the carrier portal
  final bool bookedByCarrier;
  final String? bookedByName;
  final int? carrierCompanyId;
  final String? carrierName;
  final String? contactEmail;
  final DateTime? createdAt;
  final int? customerCompanyId;
  /// INBOUND or OUTBOUND
  final String direction;
  final int dockId;
  final String? dockName;
  final DateTime endsAt;
  final int id;
  final List<AppointmentLoad> loads;
  final String? note;
  /// PO, BOL or ASN
  final String? reference;
  final DateTime startsAt;
  /// BOOKED, ARRIVED, AT_DOCK, DONE, NO_SHOW or CANCELLED
  final String status;
  /// The warehouse's time zone, to show the times in
  final String timeZone;
  final int? vendorCompanyId;
  final int warehouseId;
  final String? warehouseName;

  const Appointment({
    this.arrival,
    this.arrivalMinutes,
    this.arrivedAt,
    required this.bookedBy,
    required this.bookedByCarrier,
    this.bookedByName,
    this.carrierCompanyId,
    this.carrierName,
    this.contactEmail,
    this.createdAt,
    this.customerCompanyId,
    required this.direction,
    required this.dockId,
    this.dockName,
    required this.endsAt,
    required this.id,
    required this.loads,
    this.note,
    this.reference,
    required this.startsAt,
    required this.status,
    required this.timeZone,
    this.vendorCompanyId,
    required this.warehouseId,
    this.warehouseName,
  });

  factory Appointment.fromJson(Map<String, dynamic> json) => Appointment(
        arrival: json['arrival'] == null ? null : json['arrival'] as String,
        arrivalMinutes: json['arrivalMinutes'] == null ? null : (json['arrivalMinutes'] as num).toInt(),
        arrivedAt: json['arrivedAt'] == null ? null : DateTime.parse(json['arrivedAt'] as String),
        bookedBy: (json['bookedBy'] as num).toInt(),
        bookedByCarrier: json['bookedByCarrier'] as bool,
        bookedByName: json['bookedByName'] == null ? null : json['bookedByName'] as String,
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        contactEmail: json['contactEmail'] == null ? null : json['contactEmail'] as String,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        customerCompanyId: json['customerCompanyId'] == null ? null : (json['customerCompanyId'] as num).toInt(),
        direction: json['direction'] as String,
        dockId: (json['dockId'] as num).toInt(),
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        endsAt: DateTime.parse(json['endsAt'] as String),
        id: (json['id'] as num).toInt(),
        loads: (json['loads'] as List<dynamic>).map((e) => AppointmentLoad.fromJson(e as Map<String, dynamic>)).toList(),
        note: json['note'] == null ? null : json['note'] as String,
        reference: json['reference'] == null ? null : json['reference'] as String,
        startsAt: DateTime.parse(json['startsAt'] as String),
        status: json['status'] as String,
        timeZone: json['timeZone'] as String,
        vendorCompanyId: json['vendorCompanyId'] == null ? null : (json['vendorCompanyId'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
        warehouseName: json['warehouseName'] == null ? null : json['warehouseName'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (arrival != null) 'arrival': arrival,
        if (arrivalMinutes != null) 'arrivalMinutes': arrivalMinutes,
        if (arrivedAt != null) 'arrivedAt': arrivedAt?.toUtc().toIso8601String(),
        'bookedBy': bookedBy,
        'bookedByCarrier': bookedByCarrier,
        if (bookedByName != null) 'bookedByName': bookedByName,
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (carrierName != null) 'carrierName': carrierName,
        if (contactEmail != null) 'contactEmail': contactEmail,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (customerCompanyId != null) 'customerCompanyId': customerCompanyId,
        'direction': direction,
        'dockId': dockId,
        if (dockName != null) 'dockName': dockName,
        'endsAt': endsAt.toUtc().toIso8601String(),
        'id': id,
        'loads': loads.map((e) => e.toJson()).toList(),
        if (note != null) 'note': note,
        if (reference != null) 'reference': reference,
        'startsAt': startsAt.toUtc().toIso8601String(),
        'status': status,
        'timeZone': timeZone,
        if (vendorCompanyId != null) 'vendorCompanyId': vendorCompanyId,
        'warehouseId': warehouseId,
        if (warehouseName != null) 'warehouseName': warehouseName,
      };
}

/// A booking, by staff or a carrier.
class AppointmentDto {
  final String? contactEmail;
  /// None: the first free dock that fits
  final int? dockId;
  final List<int> loadIds;
  /// Staff only: the length; default from the loads' dock time
  final int? minutes;
  final String? note;
  final String? reference;
  final DateTime startsAt;
  /// Staff only; a carrier's comes from the loads
  final int? warehouseId;

  const AppointmentDto({
    this.contactEmail,
    this.dockId,
    required this.loadIds,
    this.minutes,
    this.note,
    this.reference,
    required this.startsAt,
    this.warehouseId,
  });

  factory AppointmentDto.fromJson(Map<String, dynamic> json) => AppointmentDto(
        contactEmail: json['contactEmail'] == null ? null : json['contactEmail'] as String,
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        loadIds: (json['loadIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        minutes: json['minutes'] == null ? null : (json['minutes'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        reference: json['reference'] == null ? null : json['reference'] as String,
        startsAt: DateTime.parse(json['startsAt'] as String),
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (contactEmail != null) 'contactEmail': contactEmail,
        if (dockId != null) 'dockId': dockId,
        'loadIds': loadIds,
        if (minutes != null) 'minutes': minutes,
        if (note != null) 'note': note,
        if (reference != null) 'reference': reference,
        'startsAt': startsAt.toUtc().toIso8601String(),
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// A load an appointment covers.
class AppointmentLoad {
  final int id;
  final int? numberOfPallets;
  final String referenceNumber;
  final String status;
  final String type;

  const AppointmentLoad({
    required this.id,
    this.numberOfPallets,
    required this.referenceNumber,
    required this.status,
    required this.type,
  });

  factory AppointmentLoad.fromJson(Map<String, dynamic> json) => AppointmentLoad(
        id: (json['id'] as num).toInt(),
        numberOfPallets: json['numberOfPallets'] == null ? null : (json['numberOfPallets'] as num).toInt(),
        referenceNumber: json['referenceNumber'] as String,
        status: json['status'] as String,
        type: json['type'] as String,
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        if (numberOfPallets != null) 'numberOfPallets': numberOfPallets,
        'referenceNumber': referenceNumber,
        'status': status,
        'type': type,
      };
}

/// What the gate learned about the truck's appointment.
class Arrival {
  final int? appointmentId;
  /// EARLY, ON_TIME, LATE, or UNSCHEDULED (no appointment)
  final String arrival;
  final String? dockName;
  /// The appointment's loads (to add to the visit)
  final List<int> loadIds;
  final int? minutes;
  final DateTime? startsAt;

  const Arrival({
    this.appointmentId,
    required this.arrival,
    this.dockName,
    required this.loadIds,
    this.minutes,
    this.startsAt,
  });

  factory Arrival.fromJson(Map<String, dynamic> json) => Arrival(
        appointmentId: json['appointmentId'] == null ? null : (json['appointmentId'] as num).toInt(),
        arrival: json['arrival'] as String,
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        loadIds: (json['loadIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        minutes: json['minutes'] == null ? null : (json['minutes'] as num).toInt(),
        startsAt: json['startsAt'] == null ? null : DateTime.parse(json['startsAt'] as String),
      );

  Map<String, dynamic> toJson() => {
        if (appointmentId != null) 'appointmentId': appointmentId,
        'arrival': arrival,
        if (dockName != null) 'dockName': dockName,
        'loadIds': loadIds,
        if (minutes != null) 'minutes': minutes,
        if (startsAt != null) 'startsAt': startsAt?.toUtc().toIso8601String(),
      };
}

/// A return that came to the dock without an RMA (`POST /returns/unauthorized`). Floor work.
class ArrivalDto {
  final int? customerId;
  /// REFUSE (nothing is received) or CREATE_RMA (an RMA is made now and received)
  final String decision;
  /// For CREATE_RMA
  final List<ArrivalLineDto>? lines;
  final String note;
  /// Finds the order, to authorize against its lines
  final String? orderNumber;
  final String? trackingNumber;
  final int warehouseId;

  const ArrivalDto({
    this.customerId,
    required this.decision,
    this.lines,
    required this.note,
    this.orderNumber,
    this.trackingNumber,
    required this.warehouseId,
  });

  factory ArrivalDto.fromJson(Map<String, dynamic> json) => ArrivalDto(
        customerId: json['customerId'] == null ? null : (json['customerId'] as num).toInt(),
        decision: json['decision'] as String,
        lines: json['lines'] == null ? null : (json['lines'] as List<dynamic>).map((e) => ArrivalLineDto.fromJson(e as Map<String, dynamic>)).toList(),
        note: json['note'] as String,
        orderNumber: json['orderNumber'] == null ? null : json['orderNumber'] as String,
        trackingNumber: json['trackingNumber'] == null ? null : json['trackingNumber'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (customerId != null) 'customerId': customerId,
        'decision': decision,
        if (lines != null) 'lines': lines?.map((e) => e.toJson()).toList(),
        'note': note,
        if (orderNumber != null) 'orderNumber': orderNumber,
        if (trackingNumber != null) 'trackingNumber': trackingNumber,
        'warehouseId': warehouseId,
      };
}

/// A line of a return that came without an RMA, made into one and received at once.
class ArrivalLineDto {
  /// SEALED, OPENED or DAMAGED
  final String condition;
  final String? gtin;
  final String? lotCode;
  final int? orderLineId;
  final int qty;
  final String returnReason;
  final List<String>? serials;
  final String? sku;
  final String? toStorageScanCode;
  final String? uom;

  const ArrivalLineDto({
    required this.condition,
    this.gtin,
    this.lotCode,
    this.orderLineId,
    required this.qty,
    required this.returnReason,
    this.serials,
    this.sku,
    this.toStorageScanCode,
    this.uom,
  });

  factory ArrivalLineDto.fromJson(Map<String, dynamic> json) => ArrivalLineDto(
        condition: json['condition'] as String,
        gtin: json['gtin'] == null ? null : json['gtin'] as String,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        orderLineId: json['orderLineId'] == null ? null : (json['orderLineId'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        returnReason: json['returnReason'] as String,
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        sku: json['sku'] == null ? null : json['sku'] as String,
        toStorageScanCode: json['toStorageScanCode'] == null ? null : json['toStorageScanCode'] as String,
        uom: json['uom'] == null ? null : json['uom'] as String,
      );

  Map<String, dynamic> toJson() => {
        'condition': condition,
        if (gtin != null) 'gtin': gtin,
        if (lotCode != null) 'lotCode': lotCode,
        if (orderLineId != null) 'orderLineId': orderLineId,
        'qty': qty,
        'returnReason': returnReason,
        if (serials != null) 'serials': serials,
        if (sku != null) 'sku': sku,
        if (toStorageScanCode != null) 'toStorageScanCode': toStorageScanCode,
        if (uom != null) 'uom': uom,
      };
}

/// What recording an unauthorized return did.
class ArrivalResult {
  final ReturnArrival arrival;
  final Rma? rma;

  const ArrivalResult({
    required this.arrival,
    this.rma,
  });

  factory ArrivalResult.fromJson(Map<String, dynamic> json) => ArrivalResult(
        arrival: ReturnArrival.fromJson(json['arrival'] as Map<String, dynamic>),
        rma: json['rma'] == null ? null : Rma.fromJson(json['rma'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'arrival': arrival.toJson(),
        if (rma != null) 'rma': rma?.toJson(),
      };
}

/// An advance ship notice: an inbound shipment, its pallets (SSCC / license plates) and what is
/// on each. Imported as a receiving load.
class AsnDto {
  /// The shipper's ASN or shipment number; must be new for the warehouse
  final String asnNumber;
  /// A carrier company (`isCarrier`)
  final int? carrierCompanyId;
  final DateTime expectedDelivery;
  final List<AsnPalletDto> pallets;
  /// The vendor company (`isVendor`) sending it; its receipt report goes to the vendor (design.md §19.2)
  final int? vendorCompanyId;
  final int warehouseId;

  const AsnDto({
    required this.asnNumber,
    this.carrierCompanyId,
    required this.expectedDelivery,
    required this.pallets,
    this.vendorCompanyId,
    required this.warehouseId,
  });

  factory AsnDto.fromJson(Map<String, dynamic> json) => AsnDto(
        asnNumber: json['asnNumber'] as String,
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        expectedDelivery: DateTime.parse(json['expectedDelivery'] as String),
        pallets: (json['pallets'] as List<dynamic>).map((e) => AsnPalletDto.fromJson(e as Map<String, dynamic>)).toList(),
        vendorCompanyId: json['vendorCompanyId'] == null ? null : (json['vendorCompanyId'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'asnNumber': asnNumber,
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        'expectedDelivery': expectedDelivery.toUtc().toIso8601String(),
        'pallets': pallets.map((e) => e.toJson()).toList(),
        if (vendorCompanyId != null) 'vendorCompanyId': vendorCompanyId,
        'warehouseId': warehouseId,
      };
}

class AsnLineDto {
  final DateTime? bestBy;
  /// A GTIN instead of (or as well as) the SKU: a case barcode gives the item and the case
  final String? gtin;
  /// Lot or batch code, used as the lot's scan code
  final String? lot;
  /// In `uom`, or the item's base unit
  final int qty;
  /// May be left empty when `gtin` is given
  final String? sku;
  /// What one base unit cost (design.md §16.10); absent means the item's standard cost
  final double? unitCost;
  /// The unit the quantity is in (e.g. CS); absent means the item's base unit
  final String? uom;

  const AsnLineDto({
    this.bestBy,
    this.gtin,
    this.lot,
    required this.qty,
    this.sku,
    this.unitCost,
    this.uom,
  });

  factory AsnLineDto.fromJson(Map<String, dynamic> json) => AsnLineDto(
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        gtin: json['gtin'] == null ? null : json['gtin'] as String,
        lot: json['lot'] == null ? null : json['lot'] as String,
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] == null ? null : json['sku'] as String,
        unitCost: json['unitCost'] == null ? null : (json['unitCost'] as num).toDouble(),
        uom: json['uom'] == null ? null : json['uom'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        if (gtin != null) 'gtin': gtin,
        if (lot != null) 'lot': lot,
        'qty': qty,
        if (sku != null) 'sku': sku,
        if (unitCost != null) 'unitCost': unitCost,
        if (uom != null) 'uom': uom,
      };
}

class AsnPalletDto {
  final List<AsnLineDto> lines;
  /// The pallet's SSCC or license plate, used as its scan code
  final String sscc;

  const AsnPalletDto({
    required this.lines,
    required this.sscc,
  });

  factory AsnPalletDto.fromJson(Map<String, dynamic> json) => AsnPalletDto(
        lines: (json['lines'] as List<dynamic>).map((e) => AsnLineDto.fromJson(e as Map<String, dynamic>)).toList(),
        sscc: json['sscc'] as String,
      );

  Map<String, dynamic> toJson() => {
        'lines': lines.map((e) => e.toJson()).toList(),
        'sscc': sscc,
      };
}

class AssignMantainanceIssueDto {
  final int assignee;

  const AssignMantainanceIssueDto({
    required this.assignee,
  });

  factory AssignMantainanceIssueDto.fromJson(Map<String, dynamic> json) => AssignMantainanceIssueDto(
        assignee: (json['assignee'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'assignee': assignee,
      };
}

class AssignTaskDto {
  /// The user to give the task to; null puts it back in the queue
  final int? userId;

  const AssignTaskDto({
    this.userId,
  });

  factory AssignTaskDto.fromJson(Map<String, dynamic> json) => AssignTaskDto(
        userId: json['userId'] == null ? null : (json['userId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (userId != null) 'userId': userId,
      };
}

/// A worker's part of one load.
class AssignedWorker {
  final DateTime endTime;
  final String name;
  final DateTime startTime;
  /// How many units (pallets or lines) the worker handles
  final int units;
  final int workerId;

  const AssignedWorker({
    required this.endTime,
    required this.name,
    required this.startTime,
    required this.units,
    required this.workerId,
  });

  factory AssignedWorker.fromJson(Map<String, dynamic> json) => AssignedWorker(
        endTime: DateTime.parse(json['endTime'] as String),
        name: json['name'] as String,
        startTime: DateTime.parse(json['startTime'] as String),
        units: (json['units'] as num).toInt(),
        workerId: (json['workerId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'endTime': endTime.toUtc().toIso8601String(),
        'name': name,
        'startTime': startTime.toUtc().toIso8601String(),
        'units': units,
        'workerId': workerId,
      };
}

/// Puts a worker on a shift, or gives them the day off.
class AssignmentDto {
  final String date;
  /// 1, 2 or 3; null or absent for a day off
  final int? shiftNumber;
  final int warehouseId;
  final int workerId;

  const AssignmentDto({
    required this.date,
    this.shiftNumber,
    required this.warehouseId,
    required this.workerId,
  });

  factory AssignmentDto.fromJson(Map<String, dynamic> json) => AssignmentDto(
        date: json['date'] as String,
        shiftNumber: json['shiftNumber'] == null ? null : (json['shiftNumber'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
        workerId: (json['workerId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'date': date,
        if (shiftNumber != null) 'shiftNumber': shiftNumber,
        'warehouseId': warehouseId,
        'workerId': workerId,
      };
}

class AttributesImportResult {
  /// Line numbers and what was wrong; nothing is changed when there are any
  final List<String> errors;
  final int updated;

  const AttributesImportResult({
    required this.errors,
    required this.updated,
  });

  factory AttributesImportResult.fromJson(Map<String, dynamic> json) => AttributesImportResult(
        errors: (json['errors'] as List<dynamic>).map((e) => e as String).toList(),
        updated: (json['updated'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'errors': errors,
        'updated': updated,
      };
}

class Availability {
  /// The local day
  final String date;
  final List<DockSlots> docks;
  /// The length asked for
  final int minutes;
  final int slotMinutes;
  final String timeZone;
  final int warehouseId;

  const Availability({
    required this.date,
    required this.docks,
    required this.minutes,
    required this.slotMinutes,
    required this.timeZone,
    required this.warehouseId,
  });

  factory Availability.fromJson(Map<String, dynamic> json) => Availability(
        date: json['date'] as String,
        docks: (json['docks'] as List<dynamic>).map((e) => DockSlots.fromJson(e as Map<String, dynamic>)).toList(),
        minutes: (json['minutes'] as num).toInt(),
        slotMinutes: (json['slotMinutes'] as num).toInt(),
        timeZone: json['timeZone'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'date': date,
        'docks': docks.map((e) => e.toJson()).toList(),
        'minutes': minutes,
        'slotMinutes': slotMinutes,
        'timeZone': timeZone,
        'warehouseId': warehouseId,
      };
}

/// The badge a worker was registered with.
class BadgeRegistrationDto {
  final String badgeCode;
  final String deviceId;
  final int id;
  final String message;

  const BadgeRegistrationDto({
    required this.badgeCode,
    required this.deviceId,
    required this.id,
    required this.message,
  });

  factory BadgeRegistrationDto.fromJson(Map<String, dynamic> json) => BadgeRegistrationDto(
        badgeCode: json['badgeCode'] as String,
        deviceId: json['deviceId'] as String,
        id: (json['id'] as num).toInt(),
        message: json['message'] as String,
      );

  Map<String, dynamic> toJson() => {
        'badgeCode': badgeCode,
        'deviceId': deviceId,
        'id': id,
        'message': message,
      };
}

/// A VICS-style straight bill of lading: the master for the load, and an underlying bill per
/// consignee.
class BillOfLading {
  final String bolNumber;
  final String? carrierName;
  final String? dockName;
  final int handlingUnits;
  final bool hazmat;
  final int loadId;
  final int pieces;
  final String? referenceNumber;
  final String? sealNumber;
  /// When it shipped, or else when it is due
  final DateTime? shipDate;
  final ManifestAddress? shipper;
  final String status;
  final List<BolStop> stops;
  /// From the truck's gate visit (design.md §15.7)
  final String? trailerNumber;
  final double? weight;

  const BillOfLading({
    required this.bolNumber,
    this.carrierName,
    this.dockName,
    required this.handlingUnits,
    required this.hazmat,
    required this.loadId,
    required this.pieces,
    this.referenceNumber,
    this.sealNumber,
    this.shipDate,
    this.shipper,
    required this.status,
    required this.stops,
    this.trailerNumber,
    this.weight,
  });

  factory BillOfLading.fromJson(Map<String, dynamic> json) => BillOfLading(
        bolNumber: json['bolNumber'] as String,
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        handlingUnits: (json['handlingUnits'] as num).toInt(),
        hazmat: json['hazmat'] as bool,
        loadId: (json['loadId'] as num).toInt(),
        pieces: (json['pieces'] as num).toInt(),
        referenceNumber: json['referenceNumber'] == null ? null : json['referenceNumber'] as String,
        sealNumber: json['sealNumber'] == null ? null : json['sealNumber'] as String,
        shipDate: json['shipDate'] == null ? null : DateTime.parse(json['shipDate'] as String),
        shipper: json['shipper'] == null ? null : ManifestAddress.fromJson(json['shipper'] as Map<String, dynamic>),
        status: json['status'] as String,
        stops: (json['stops'] as List<dynamic>).map((e) => BolStop.fromJson(e as Map<String, dynamic>)).toList(),
        trailerNumber: json['trailerNumber'] == null ? null : json['trailerNumber'] as String,
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'bolNumber': bolNumber,
        if (carrierName != null) 'carrierName': carrierName,
        if (dockName != null) 'dockName': dockName,
        'handlingUnits': handlingUnits,
        'hazmat': hazmat,
        'loadId': loadId,
        'pieces': pieces,
        if (referenceNumber != null) 'referenceNumber': referenceNumber,
        if (sealNumber != null) 'sealNumber': sealNumber,
        if (shipDate != null) 'shipDate': shipDate?.toUtc().toIso8601String(),
        if (shipper != null) 'shipper': shipper?.toJson(),
        'status': status,
        'stops': stops.map((e) => e.toJson()).toList(),
        if (trailerNumber != null) 'trailerNumber': trailerNumber,
        if (weight != null) 'weight': weight,
      };
}

/// A line of the carrier information: one per freight description on a stop.
class BolCommodity {
  /// The item names, or the hazmat description of a hazardous item
  final String description;
  final String? freightClass;
  final bool hazmat;
  final String? nmfcCode;
  final int pieces;
  /// Item weight × pieces; null when an item has no weight
  final double? weight;

  const BolCommodity({
    required this.description,
    this.freightClass,
    required this.hazmat,
    this.nmfcCode,
    required this.pieces,
    this.weight,
  });

  factory BolCommodity.fromJson(Map<String, dynamic> json) => BolCommodity(
        description: json['description'] as String,
        freightClass: json['freightClass'] == null ? null : json['freightClass'] as String,
        hazmat: json['hazmat'] as bool,
        nmfcCode: json['nmfcCode'] == null ? null : json['nmfcCode'] as String,
        pieces: (json['pieces'] as num).toInt(),
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'description': description,
        if (freightClass != null) 'freightClass': freightClass,
        'hazmat': hazmat,
        if (nmfcCode != null) 'nmfcCode': nmfcCode,
        'pieces': pieces,
        if (weight != null) 'weight': weight,
      };
}

/// A customer order on a stop.
class BolOrder {
  final int cartons;
  final String? customerPo;
  final int orderId;
  final String orderNumber;
  final int pieces;
  final double? weight;

  const BolOrder({
    required this.cartons,
    this.customerPo,
    required this.orderId,
    required this.orderNumber,
    required this.pieces,
    this.weight,
  });

  factory BolOrder.fromJson(Map<String, dynamic> json) => BolOrder(
        cartons: (json['cartons'] as num).toInt(),
        customerPo: json['customerPo'] == null ? null : json['customerPo'] as String,
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        pieces: (json['pieces'] as num).toInt(),
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'cartons': cartons,
        if (customerPo != null) 'customerPo': customerPo,
        'orderId': orderId,
        'orderNumber': orderNumber,
        'pieces': pieces,
        if (weight != null) 'weight': weight,
      };
}

/// An underlying bill of lading: one consignee.
class BolStop {
  /// The master number with the stop, e.g. BOL-DEMO-SHIP-1-1
  final String bolNumber;
  final int cartons;
  final List<BolCommodity> commodities;
  final ManifestAddress consignee;
  /// Cartons, plus outbound pallets holding unpacked stock
  final int handlingUnits;
  final bool hazmat;
  /// The orders' delivery instructions
  final List<String> instructions;
  final List<BolOrder> orders;
  final int pallets;
  final int pieces;
  /// 1, 2, …
  final int stop;
  /// Gross weight: cartons as weighed, unpacked stock by item weight; null if any is unknown
  final double? weight;

  const BolStop({
    required this.bolNumber,
    required this.cartons,
    required this.commodities,
    required this.consignee,
    required this.handlingUnits,
    required this.hazmat,
    required this.instructions,
    required this.orders,
    required this.pallets,
    required this.pieces,
    required this.stop,
    this.weight,
  });

  factory BolStop.fromJson(Map<String, dynamic> json) => BolStop(
        bolNumber: json['bolNumber'] as String,
        cartons: (json['cartons'] as num).toInt(),
        commodities: (json['commodities'] as List<dynamic>).map((e) => BolCommodity.fromJson(e as Map<String, dynamic>)).toList(),
        consignee: ManifestAddress.fromJson(json['consignee'] as Map<String, dynamic>),
        handlingUnits: (json['handlingUnits'] as num).toInt(),
        hazmat: json['hazmat'] as bool,
        instructions: (json['instructions'] as List<dynamic>).map((e) => e as String).toList(),
        orders: (json['orders'] as List<dynamic>).map((e) => BolOrder.fromJson(e as Map<String, dynamic>)).toList(),
        pallets: (json['pallets'] as num).toInt(),
        pieces: (json['pieces'] as num).toInt(),
        stop: (json['stop'] as num).toInt(),
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'bolNumber': bolNumber,
        'cartons': cartons,
        'commodities': commodities.map((e) => e.toJson()).toList(),
        'consignee': consignee.toJson(),
        'handlingUnits': handlingUnits,
        'hazmat': hazmat,
        'instructions': instructions,
        'orders': orders.map((e) => e.toJson()).toList(),
        'pallets': pallets,
        'pieces': pieces,
        'stop': stop,
        if (weight != null) 'weight': weight,
      };
}

class Bom {
  final DateTime effectiveFrom;
  final int id;
  final String kitSku;
  final List<BomLine> lines;

  const Bom({
    required this.effectiveFrom,
    required this.id,
    required this.kitSku,
    required this.lines,
  });

  factory Bom.fromJson(Map<String, dynamic> json) => Bom(
        effectiveFrom: DateTime.parse(json['effectiveFrom'] as String),
        id: (json['id'] as num).toInt(),
        kitSku: json['kitSku'] as String,
        lines: (json['lines'] as List<dynamic>).map((e) => BomLine.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'effectiveFrom': effectiveFrom.toUtc().toIso8601String(),
        'id': id,
        'kitSku': kitSku,
        'lines': lines.map((e) => e.toJson()).toList(),
      };
}

class BomDto {
  final List<BomLine> lines;

  const BomDto({
    required this.lines,
  });

  factory BomDto.fromJson(Map<String, dynamic> json) => BomDto(
        lines: (json['lines'] as List<dynamic>).map((e) => BomLine.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'lines': lines.map((e) => e.toJson()).toList(),
      };
}

class BomLine {
  final String componentSku;
  /// Base units in one kit
  final int qty;

  const BomLine({
    required this.componentSku,
    required this.qty,
  });

  factory BomLine.fromJson(Map<String, dynamic> json) => BomLine(
        componentSku: json['componentSku'] as String,
        qty: (json['qty'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'componentSku': componentSku,
        'qty': qty,
      };
}

/// The shift to build a load schedule for.
class BuildScheduleDto {
  /// The shift's code, `YYYY-MM-DD-N`
  final String shiftId;
  final int warehouseId;

  const BuildScheduleDto({
    required this.shiftId,
    required this.warehouseId,
  });

  factory BuildScheduleDto.fromJson(Map<String, dynamic> json) => BuildScheduleDto(
        shiftId: json['shiftId'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'shiftId': shiftId,
        'warehouseId': warehouseId,
      };
}

class BuildScheduleResponse {
  final String message;
  final List<ScheduledWork> work;

  const BuildScheduleResponse({
    required this.message,
    required this.work,
  });

  factory BuildScheduleResponse.fromJson(Map<String, dynamic> json) => BuildScheduleResponse(
        message: json['message'] as String,
        work: (json['work'] as List<dynamic>).map((e) => ScheduledWork.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'message': message,
        'work': work.map((e) => e.toJson()).toList(),
      };
}

/// One action on several tasks (`PUT /tasks/bulk`).
class BulkTasksDto {
  /// ASSIGN (with `userId`, or none for the queue), PRIORITY (with `priority`), HOLD or RELEASE
  final String action;
  final List<int> ids;
  final int? priority;
  final int? userId;

  const BulkTasksDto({
    required this.action,
    required this.ids,
    this.priority,
    this.userId,
  });

  factory BulkTasksDto.fromJson(Map<String, dynamic> json) => BulkTasksDto(
        action: json['action'] as String,
        ids: (json['ids'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        priority: json['priority'] == null ? null : (json['priority'] as num).toInt(),
        userId: json['userId'] == null ? null : (json['userId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'action': action,
        'ids': ids,
        if (priority != null) 'priority': priority,
        if (userId != null) 'userId': userId,
      };
}

class BuyLabelDto {
  /// One of the rates of the carton's latest quote
  final String rateId;

  const BuyLabelDto({
    required this.rateId,
  });

  factory BuyLabelDto.fromJson(Map<String, dynamic> json) => BuyLabelDto(
        rateId: json['rateId'] as String,
      );

  Map<String, dynamic> toJson() => {
        'rateId': rateId,
      };
}

class Carrier {
  final String? contactEmail;
  final String? contactName;
  final String? contactPhone;
  final int id;
  final String name;

  const Carrier({
    this.contactEmail,
    this.contactName,
    this.contactPhone,
    required this.id,
    required this.name,
  });

  factory Carrier.fromJson(Map<String, dynamic> json) => Carrier(
        contactEmail: json['contactEmail'] == null ? null : json['contactEmail'] as String,
        contactName: json['contactName'] == null ? null : json['contactName'] as String,
        contactPhone: json['contactPhone'] == null ? null : json['contactPhone'] as String,
        id: (json['id'] as num).toInt(),
        name: json['name'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (contactEmail != null) 'contactEmail': contactEmail,
        if (contactName != null) 'contactName': contactName,
        if (contactPhone != null) 'contactPhone': contactPhone,
        'id': id,
        'name': name,
      };
}

/// A carrier's booking.
class CarrierBookingDto {
  final String? contactEmail;
  /// One of the docks the availability offered; none: the first free
  final int? dockId;
  final List<int> loadIds;
  final String? note;
  final String? reference;
  final DateTime startsAt;

  const CarrierBookingDto({
    this.contactEmail,
    this.dockId,
    required this.loadIds,
    this.note,
    this.reference,
    required this.startsAt,
  });

  factory CarrierBookingDto.fromJson(Map<String, dynamic> json) => CarrierBookingDto(
        contactEmail: json['contactEmail'] == null ? null : json['contactEmail'] as String,
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        loadIds: (json['loadIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        note: json['note'] == null ? null : json['note'] as String,
        reference: json['reference'] == null ? null : json['reference'] as String,
        startsAt: DateTime.parse(json['startsAt'] as String),
      );

  Map<String, dynamic> toJson() => {
        if (contactEmail != null) 'contactEmail': contactEmail,
        if (dockId != null) 'dockId': dockId,
        'loadIds': loadIds,
        if (note != null) 'note': note,
        if (reference != null) 'reference': reference,
        'startsAt': startsAt.toUtc().toIso8601String(),
      };
}

/// One of the carrier's loads.
class CarrierLoad {
  /// The live appointment, if booked
  final int? appointmentId;
  final DateTime? appointmentStartsAt;
  final String? appointmentStatus;
  final DateTime expectedDelivery;
  final int id;
  final int? numberOfPallets;
  final String referenceNumber;
  final String status;
  final String timeZone;
  final String type;
  final int warehouseId;
  final String? warehouseName;

  const CarrierLoad({
    this.appointmentId,
    this.appointmentStartsAt,
    this.appointmentStatus,
    required this.expectedDelivery,
    required this.id,
    this.numberOfPallets,
    required this.referenceNumber,
    required this.status,
    required this.timeZone,
    required this.type,
    required this.warehouseId,
    this.warehouseName,
  });

  factory CarrierLoad.fromJson(Map<String, dynamic> json) => CarrierLoad(
        appointmentId: json['appointmentId'] == null ? null : (json['appointmentId'] as num).toInt(),
        appointmentStartsAt: json['appointmentStartsAt'] == null ? null : DateTime.parse(json['appointmentStartsAt'] as String),
        appointmentStatus: json['appointmentStatus'] == null ? null : json['appointmentStatus'] as String,
        expectedDelivery: DateTime.parse(json['expectedDelivery'] as String),
        id: (json['id'] as num).toInt(),
        numberOfPallets: json['numberOfPallets'] == null ? null : (json['numberOfPallets'] as num).toInt(),
        referenceNumber: json['referenceNumber'] as String,
        status: json['status'] as String,
        timeZone: json['timeZone'] as String,
        type: json['type'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
        warehouseName: json['warehouseName'] == null ? null : json['warehouseName'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (appointmentId != null) 'appointmentId': appointmentId,
        if (appointmentStartsAt != null) 'appointmentStartsAt': appointmentStartsAt?.toUtc().toIso8601String(),
        if (appointmentStatus != null) 'appointmentStatus': appointmentStatus,
        'expectedDelivery': expectedDelivery.toUtc().toIso8601String(),
        'id': id,
        if (numberOfPallets != null) 'numberOfPallets': numberOfPallets,
        'referenceNumber': referenceNumber,
        'status': status,
        'timeZone': timeZone,
        'type': type,
        'warehouseId': warehouseId,
        if (warehouseName != null) 'warehouseName': warehouseName,
      };
}

/// A carrier's change.
class CarrierRescheduleDto {
  final int? dockId;
  final String? note;
  final DateTime startsAt;

  const CarrierRescheduleDto({
    this.dockId,
    this.note,
    required this.startsAt,
  });

  factory CarrierRescheduleDto.fromJson(Map<String, dynamic> json) => CarrierRescheduleDto(
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        startsAt: DateTime.parse(json['startsAt'] as String),
      );

  Map<String, dynamic> toJson() => {
        if (dockId != null) 'dockId': dockId,
        if (note != null) 'note': note,
        'startsAt': startsAt.toUtc().toIso8601String(),
      };
}

class CarrierUser {
  /// Whether they have set their password
  final bool accepted;
  final bool active;
  final String emailAddress;
  final String firstName;
  final int id;
  /// An unused invitation's expiry: they haven't set a password yet
  final DateTime? invitationExpiresAt;
  final String lastName;
  final String username;

  const CarrierUser({
    required this.accepted,
    required this.active,
    required this.emailAddress,
    required this.firstName,
    required this.id,
    this.invitationExpiresAt,
    required this.lastName,
    required this.username,
  });

  factory CarrierUser.fromJson(Map<String, dynamic> json) => CarrierUser(
        accepted: json['accepted'] as bool,
        active: json['active'] as bool,
        emailAddress: json['emailAddress'] as String,
        firstName: json['firstName'] as String,
        id: (json['id'] as num).toInt(),
        invitationExpiresAt: json['invitationExpiresAt'] == null ? null : DateTime.parse(json['invitationExpiresAt'] as String),
        lastName: json['lastName'] as String,
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        'accepted': accepted,
        'active': active,
        'emailAddress': emailAddress,
        'firstName': firstName,
        'id': id,
        if (invitationExpiresAt != null) 'invitationExpiresAt': invitationExpiresAt?.toUtc().toIso8601String(),
        'lastName': lastName,
        'username': username,
      };
}

class Carton {
  final int? cartonTypeId;
  final String? cartonTypeName;
  final DateTime? closedAt;
  final List<CartonContent> contents;
  final double? expectedWeight;
  final double? height;
  final int id;
  final double? length;
  final int? loadId;
  final int orderId;
  final String orderNumber;
  final String? packedByName;
  /// SSCC-18
  final String? scanCode;
  /// OPEN, CLOSED, LOADED or CANCELLED
  final String status;
  final String? trackingNumber;
  final int warehouseId;
  final double? weight;
  final String? weightOverrideNote;
  final double? width;

  const Carton({
    this.cartonTypeId,
    this.cartonTypeName,
    this.closedAt,
    required this.contents,
    this.expectedWeight,
    this.height,
    required this.id,
    this.length,
    this.loadId,
    required this.orderId,
    required this.orderNumber,
    this.packedByName,
    this.scanCode,
    required this.status,
    this.trackingNumber,
    required this.warehouseId,
    this.weight,
    this.weightOverrideNote,
    this.width,
  });

  factory Carton.fromJson(Map<String, dynamic> json) => Carton(
        cartonTypeId: json['cartonTypeId'] == null ? null : (json['cartonTypeId'] as num).toInt(),
        cartonTypeName: json['cartonTypeName'] == null ? null : json['cartonTypeName'] as String,
        closedAt: json['closedAt'] == null ? null : DateTime.parse(json['closedAt'] as String),
        contents: (json['contents'] as List<dynamic>).map((e) => CartonContent.fromJson(e as Map<String, dynamic>)).toList(),
        expectedWeight: json['expectedWeight'] == null ? null : (json['expectedWeight'] as num).toDouble(),
        height: json['height'] == null ? null : (json['height'] as num).toDouble(),
        id: (json['id'] as num).toInt(),
        length: json['length'] == null ? null : (json['length'] as num).toDouble(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        packedByName: json['packedByName'] == null ? null : json['packedByName'] as String,
        scanCode: json['scanCode'] == null ? null : json['scanCode'] as String,
        status: json['status'] as String,
        trackingNumber: json['trackingNumber'] == null ? null : json['trackingNumber'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
        weightOverrideNote: json['weightOverrideNote'] == null ? null : json['weightOverrideNote'] as String,
        width: json['width'] == null ? null : (json['width'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (cartonTypeId != null) 'cartonTypeId': cartonTypeId,
        if (cartonTypeName != null) 'cartonTypeName': cartonTypeName,
        if (closedAt != null) 'closedAt': closedAt?.toUtc().toIso8601String(),
        'contents': contents.map((e) => e.toJson()).toList(),
        if (expectedWeight != null) 'expectedWeight': expectedWeight,
        if (height != null) 'height': height,
        'id': id,
        if (length != null) 'length': length,
        if (loadId != null) 'loadId': loadId,
        'orderId': orderId,
        'orderNumber': orderNumber,
        if (packedByName != null) 'packedByName': packedByName,
        if (scanCode != null) 'scanCode': scanCode,
        'status': status,
        if (trackingNumber != null) 'trackingNumber': trackingNumber,
        'warehouseId': warehouseId,
        if (weight != null) 'weight': weight,
        if (weightOverrideNote != null) 'weightOverrideNote': weightOverrideNote,
        if (width != null) 'width': width,
      };
}

class CartonContent {
  final int id;
  final int lotId;
  final String? lotScanCode;
  final int orderLineId;
  final int pickId;
  final int qty;
  final String sku;

  const CartonContent({
    required this.id,
    required this.lotId,
    this.lotScanCode,
    required this.orderLineId,
    required this.pickId,
    required this.qty,
    required this.sku,
  });

  factory CartonContent.fromJson(Map<String, dynamic> json) => CartonContent(
        id: (json['id'] as num).toInt(),
        lotId: (json['lotId'] as num).toInt(),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        orderLineId: (json['orderLineId'] as num).toInt(),
        pickId: (json['pickId'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        'lotId': lotId,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        'orderLineId': orderLineId,
        'pickId': pickId,
        'qty': qty,
        'sku': sku,
      };
}

/// The label printed on a carton.
class CartonLabel {
  final String? carrierName;
  final int cartonCount;
  /// "2 of 3" among the order's cartons on the load
  final int cartonNumber;
  final List<SuggestedItem> contents;
  final String? customerPo;
  final String? loadReference;
  final String orderNumber;
  final List<String> shipFrom;
  final List<String> shipTo;
  /// SSCC-18; the bar code is `(00)` and these digits
  final String sscc;
  final double? weight;

  const CartonLabel({
    this.carrierName,
    required this.cartonCount,
    required this.cartonNumber,
    required this.contents,
    this.customerPo,
    this.loadReference,
    required this.orderNumber,
    required this.shipFrom,
    required this.shipTo,
    required this.sscc,
    this.weight,
  });

  factory CartonLabel.fromJson(Map<String, dynamic> json) => CartonLabel(
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        cartonCount: (json['cartonCount'] as num).toInt(),
        cartonNumber: (json['cartonNumber'] as num).toInt(),
        contents: (json['contents'] as List<dynamic>).map((e) => SuggestedItem.fromJson(e as Map<String, dynamic>)).toList(),
        customerPo: json['customerPo'] == null ? null : json['customerPo'] as String,
        loadReference: json['loadReference'] == null ? null : json['loadReference'] as String,
        orderNumber: json['orderNumber'] as String,
        shipFrom: (json['shipFrom'] as List<dynamic>).map((e) => e as String).toList(),
        shipTo: (json['shipTo'] as List<dynamic>).map((e) => e as String).toList(),
        sscc: json['sscc'] as String,
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierName != null) 'carrierName': carrierName,
        'cartonCount': cartonCount,
        'cartonNumber': cartonNumber,
        'contents': contents.map((e) => e.toJson()).toList(),
        if (customerPo != null) 'customerPo': customerPo,
        if (loadReference != null) 'loadReference': loadReference,
        'orderNumber': orderNumber,
        'shipFrom': shipFrom,
        'shipTo': shipTo,
        'sscc': sscc,
        if (weight != null) 'weight': weight,
      };
}

class CartonType {
  final double height;
  final int id;
  /// Inner size, in the items' units
  final double length;
  final double maxWeight;
  final String name;
  final double tareWeight;
  /// 0: every warehouse
  final int warehouseId;
  final double width;

  const CartonType({
    required this.height,
    required this.id,
    required this.length,
    required this.maxWeight,
    required this.name,
    required this.tareWeight,
    required this.warehouseId,
    required this.width,
  });

  factory CartonType.fromJson(Map<String, dynamic> json) => CartonType(
        height: (json['height'] as num).toDouble(),
        id: (json['id'] as num).toInt(),
        length: (json['length'] as num).toDouble(),
        maxWeight: (json['maxWeight'] as num).toDouble(),
        name: json['name'] as String,
        tareWeight: (json['tareWeight'] as num).toDouble(),
        warehouseId: (json['warehouseId'] as num).toInt(),
        width: (json['width'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'height': height,
        'id': id,
        'length': length,
        'maxWeight': maxWeight,
        'name': name,
        'tareWeight': tareWeight,
        'warehouseId': warehouseId,
        'width': width,
      };
}

class CartonTypeDto {
  final double height;
  final double length;
  final double maxWeight;
  final String name;
  final double? tareWeight;
  final int? warehouseId;
  final double width;

  const CartonTypeDto({
    required this.height,
    required this.length,
    required this.maxWeight,
    required this.name,
    this.tareWeight,
    this.warehouseId,
    required this.width,
  });

  factory CartonTypeDto.fromJson(Map<String, dynamic> json) => CartonTypeDto(
        height: (json['height'] as num).toDouble(),
        length: (json['length'] as num).toDouble(),
        maxWeight: (json['maxWeight'] as num).toDouble(),
        name: json['name'] as String,
        tareWeight: json['tareWeight'] == null ? null : (json['tareWeight'] as num).toDouble(),
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
        width: (json['width'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'height': height,
        'length': length,
        'maxWeight': maxWeight,
        'name': name,
        if (tareWeight != null) 'tareWeight': tareWeight,
        if (warehouseId != null) 'warehouseId': warehouseId,
        'width': width,
      };
}

class CheckInDto {
  final int? carrierCompanyId;
  /// A carrier not in the companies list
  final String? carrierName;
  /// TRAILER or CONTAINER (default TRAILER)
  final String? containerType;
  final String? driverLicense;
  final String? driverLicenseState;
  final String driverName;
  final String? driverPhone;
  /// A trailer already in the yard that this truck takes away (a hook; design.md §19.3). It
  /// leaves at check-out.
  final String? hookTrailerNumber;
  /// Loads by id
  final List<int>? loadIds;
  final String? notes;
  final String plateNumber;
  /// Loads by reference (PO/BOL/ASN) number, as the driver's paperwork shows it
  final List<String>? referenceNumbers;
  final String? sealNumber;
  final String? trailerNumber;
  final int warehouseId;

  const CheckInDto({
    this.carrierCompanyId,
    this.carrierName,
    this.containerType,
    this.driverLicense,
    this.driverLicenseState,
    required this.driverName,
    this.driverPhone,
    this.hookTrailerNumber,
    this.loadIds,
    this.notes,
    required this.plateNumber,
    this.referenceNumbers,
    this.sealNumber,
    this.trailerNumber,
    required this.warehouseId,
  });

  factory CheckInDto.fromJson(Map<String, dynamic> json) => CheckInDto(
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        containerType: json['containerType'] == null ? null : json['containerType'] as String,
        driverLicense: json['driverLicense'] == null ? null : json['driverLicense'] as String,
        driverLicenseState: json['driverLicenseState'] == null ? null : json['driverLicenseState'] as String,
        driverName: json['driverName'] as String,
        driverPhone: json['driverPhone'] == null ? null : json['driverPhone'] as String,
        hookTrailerNumber: json['hookTrailerNumber'] == null ? null : json['hookTrailerNumber'] as String,
        loadIds: json['loadIds'] == null ? null : (json['loadIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        notes: json['notes'] == null ? null : json['notes'] as String,
        plateNumber: json['plateNumber'] as String,
        referenceNumbers: json['referenceNumbers'] == null ? null : (json['referenceNumbers'] as List<dynamic>).map((e) => e as String).toList(),
        sealNumber: json['sealNumber'] == null ? null : json['sealNumber'] as String,
        trailerNumber: json['trailerNumber'] == null ? null : json['trailerNumber'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (carrierName != null) 'carrierName': carrierName,
        if (containerType != null) 'containerType': containerType,
        if (driverLicense != null) 'driverLicense': driverLicense,
        if (driverLicenseState != null) 'driverLicenseState': driverLicenseState,
        'driverName': driverName,
        if (driverPhone != null) 'driverPhone': driverPhone,
        if (hookTrailerNumber != null) 'hookTrailerNumber': hookTrailerNumber,
        if (loadIds != null) 'loadIds': loadIds,
        if (notes != null) 'notes': notes,
        'plateNumber': plateNumber,
        if (referenceNumbers != null) 'referenceNumbers': referenceNumbers,
        if (sealNumber != null) 'sealNumber': sealNumber,
        if (trailerNumber != null) 'trailerNumber': trailerNumber,
        'warehouseId': warehouseId,
      };
}

class CheckInResponse {
  /// The dock appointment matched, and whether the truck is early, on time or late
  /// (design.md §19.1); UNSCHEDULED when it has none
  final Arrival appointment;
  /// Each load's dock, where it has one, to send the driver to
  final List<String> docks;
  /// The yard trailer this truck takes away, if it hooks one
  final int? hookedTrailerId;
  final int id;
  final List<int> loadIds;
  final String message;
  final Placement? trailer;

  const CheckInResponse({
    required this.appointment,
    required this.docks,
    this.hookedTrailerId,
    required this.id,
    required this.loadIds,
    required this.message,
    this.trailer,
  });

  factory CheckInResponse.fromJson(Map<String, dynamic> json) => CheckInResponse(
        appointment: Arrival.fromJson(json['appointment'] as Map<String, dynamic>),
        docks: (json['docks'] as List<dynamic>).map((e) => e as String).toList(),
        hookedTrailerId: json['hookedTrailerId'] == null ? null : (json['hookedTrailerId'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        loadIds: (json['loadIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        message: json['message'] as String,
        trailer: json['trailer'] == null ? null : Placement.fromJson(json['trailer'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'appointment': appointment.toJson(),
        'docks': docks,
        if (hookedTrailerId != null) 'hookedTrailerId': hookedTrailerId,
        'id': id,
        'loadIds': loadIds,
        'message': message,
        if (trailer != null) 'trailer': trailer?.toJson(),
      };
}

/// Checking a truck out.
class CheckOutDto {
  /// The driver leaves without the trailer they brought: it stays in the yard (a drop)
  final bool? dropTrailer;

  const CheckOutDto({
    this.dropTrailer,
  });

  factory CheckOutDto.fromJson(Map<String, dynamic> json) => CheckOutDto(
        dropTrailer: json['dropTrailer'] == null ? null : json['dropTrailer'] as bool,
      );

  Map<String, dynamic> toJson() => {
        if (dropTrailer != null) 'dropTrailer': dropTrailer,
      };
}

class CheckResult {
  /// The checklist item
  final String item;
  final String? note;
  final bool passed;

  const CheckResult({
    required this.item,
    this.note,
    required this.passed,
  });

  factory CheckResult.fromJson(Map<String, dynamic> json) => CheckResult(
        item: json['item'] as String,
        note: json['note'] == null ? null : json['note'] as String,
        passed: json['passed'] as bool,
      );

  Map<String, dynamic> toJson() => {
        'item': item,
        if (note != null) 'note': note,
        'passed': passed,
      };
}

class ClassChange {
  final String changedAt;
  final String newClass;
  final String? oldClass;
  final String sku;
  /// RUN or MANUAL
  final String source;

  const ClassChange({
    required this.changedAt,
    required this.newClass,
    this.oldClass,
    required this.sku,
    required this.source,
  });

  factory ClassChange.fromJson(Map<String, dynamic> json) => ClassChange(
        changedAt: json['changedAt'] as String,
        newClass: json['newClass'] as String,
        oldClass: json['oldClass'] == null ? null : json['oldClass'] as String,
        sku: json['sku'] as String,
        source: json['source'] as String,
      );

  Map<String, dynamic> toJson() => {
        'changedAt': changedAt,
        'newClass': newClass,
        if (oldClass != null) 'oldClass': oldClass,
        'sku': sku,
        'source': source,
      };
}

/// Locking a class by hand (`abcClass`), or unlocking it (null).
class ClassDto {
  /// A, B, C or N to lock it; null to unlock (the computed class applies again)
  final String? abcClass;

  const ClassDto({
    this.abcClass,
  });

  factory ClassDto.fromJson(Map<String, dynamic> json) => ClassDto(
        abcClass: json['abcClass'] == null ? null : json['abcClass'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (abcClass != null) 'abcClass': abcClass,
      };
}

/// One class in the ABC report.
class ClassSummary {
  final String abcClass;
  final int pickLines;
  /// % of all pick lines
  final double shareOfLines;
  /// % of all units picked
  final double shareOfUnits;
  final int skus;
  final int units;
  /// Only with VIEW_FINANCIALS
  final double? value;

  const ClassSummary({
    required this.abcClass,
    required this.pickLines,
    required this.shareOfLines,
    required this.shareOfUnits,
    required this.skus,
    required this.units,
    this.value,
  });

  factory ClassSummary.fromJson(Map<String, dynamic> json) => ClassSummary(
        abcClass: json['abcClass'] as String,
        pickLines: (json['pickLines'] as num).toInt(),
        shareOfLines: (json['shareOfLines'] as num).toDouble(),
        shareOfUnits: (json['shareOfUnits'] as num).toDouble(),
        skus: (json['skus'] as num).toInt(),
        units: (json['units'] as num).toInt(),
        value: json['value'] == null ? null : (json['value'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'abcClass': abcClass,
        'pickLines': pickLines,
        'shareOfLines': shareOfLines,
        'shareOfUnits': shareOfUnits,
        'skus': skus,
        'units': units,
        if (value != null) 'value': value,
      };
}

class CloseCartonDto {
  final double? height;
  /// Outer size; default: the carton type's
  final double? length;
  /// Accept a weight outside the tolerance (MANAGE_OPERATIONS), saying why
  final String? overrideNote;
  /// Measured weight, in the items' units
  final double weight;
  final double? width;

  const CloseCartonDto({
    this.height,
    this.length,
    this.overrideNote,
    required this.weight,
    this.width,
  });

  factory CloseCartonDto.fromJson(Map<String, dynamic> json) => CloseCartonDto(
        height: json['height'] == null ? null : (json['height'] as num).toDouble(),
        length: json['length'] == null ? null : (json['length'] as num).toDouble(),
        overrideNote: json['overrideNote'] == null ? null : json['overrideNote'] as String,
        weight: (json['weight'] as num).toDouble(),
        width: json['width'] == null ? null : (json['width'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (height != null) 'height': height,
        if (length != null) 'length': length,
        if (overrideNote != null) 'overrideNote': overrideNote,
        'weight': weight,
        if (width != null) 'width': width,
      };
}

class Cluster {
  /// Empty when no cluster wave has orders waiting
  final List<ClusterTote> totes;
  final int? waveId;
  final String? waveName;

  const Cluster({
    required this.totes,
    this.waveId,
    this.waveName,
  });

  factory Cluster.fromJson(Map<String, dynamic> json) => Cluster(
        totes: (json['totes'] as List<dynamic>).map((e) => ClusterTote.fromJson(e as Map<String, dynamic>)).toList(),
        waveId: json['waveId'] == null ? null : (json['waveId'] as num).toInt(),
        waveName: json['waveName'] == null ? null : json['waveName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'totes': totes.map((e) => e.toJson()).toList(),
        if (waveId != null) 'waveId': waveId,
        if (waveName != null) 'waveName': waveName,
      };
}

class ClusterTote {
  final int orderId;
  final String orderNumber;
  final int tasks;
  final String toteScanCode;

  const ClusterTote({
    required this.orderId,
    required this.orderNumber,
    required this.tasks,
    required this.toteScanCode,
  });

  factory ClusterTote.fromJson(Map<String, dynamic> json) => ClusterTote(
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        tasks: (json['tasks'] as num).toInt(),
        toteScanCode: json['toteScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'orderId': orderId,
        'orderNumber': orderNumber,
        'tasks': tasks,
        'toteScanCode': toteScanCode,
      };
}

class CodeCount {
  final int code;
  final int count;
  final String name;

  const CodeCount({
    required this.code,
    required this.count,
    required this.name,
  });

  factory CodeCount.fromJson(Map<String, dynamic> json) => CodeCount(
        code: (json['code'] as num).toInt(),
        count: (json['count'] as num).toInt(),
        name: json['name'] as String,
      );

  Map<String, dynamic> toJson() => {
        'code': code,
        'count': count,
        'name': name,
      };
}

/// What was shipped of one item in a warehouse between two dates, and what it cost (the SHIP
/// ledger rows' value; design.md §16.10).
class CogsRow {
  /// The cost of what was shipped; rows with no cost are left out (see `qtyWithoutCost`)
  final double cost;
  final String? name;
  final int qty;
  /// Returned by customers in the same days (RETURN rows; design.md §18.2)
  final int qtyReturned;
  final int qtyWithoutCost;
  /// What the returns came back at
  final double returnedCost;
  final String sku;
  final String warehouse;
  final int warehouseId;

  const CogsRow({
    required this.cost,
    this.name,
    required this.qty,
    required this.qtyReturned,
    required this.qtyWithoutCost,
    required this.returnedCost,
    required this.sku,
    required this.warehouse,
    required this.warehouseId,
  });

  factory CogsRow.fromJson(Map<String, dynamic> json) => CogsRow(
        cost: (json['cost'] as num).toDouble(),
        name: json['name'] == null ? null : json['name'] as String,
        qty: (json['qty'] as num).toInt(),
        qtyReturned: (json['qtyReturned'] as num).toInt(),
        qtyWithoutCost: (json['qtyWithoutCost'] as num).toInt(),
        returnedCost: (json['returnedCost'] as num).toDouble(),
        sku: json['sku'] as String,
        warehouse: json['warehouse'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'cost': cost,
        if (name != null) 'name': name,
        'qty': qty,
        'qtyReturned': qtyReturned,
        'qtyWithoutCost': qtyWithoutCost,
        'returnedCost': returnedCost,
        'sku': sku,
        'warehouse': warehouse,
        'warehouseId': warehouseId,
      };
}

class CompanyDto {
  /// METADATA: Active flag
  final bool? active;
  final AddressDto? address;
  /// Address id of primary address
  final int? addressId;
  /// Contact email for company
  final String? contactEmail;
  /// Contact fax for company
  final String? contactFax;
  /// Contact name for company
  final String? contactName;
  /// Contact phone number for company
  final String? contactPhone;
  /// Contact URL for company
  final String? contactUrl;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  /// A carrier's free time in the yard before detention, in hours (design.md §19.3)
  final int? detentionFreeHours;
  /// Unique identifier
  final int? id;
  /// Flag indicating if company is a carrier
  final bool isCarrier;
  /// Flag indicating if company is a customer
  final bool isCustomer;
  /// Flag indicating if company is a vendor
  final bool isVendor;
  /// Company name
  final String name;
  /// Where a vendor wants receipt reports (design.md §19.2); else `contactEmail`
  final String? receivingReportEmail;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;

  const CompanyDto({
    this.active,
    this.address,
    this.addressId,
    this.contactEmail,
    this.contactFax,
    this.contactName,
    this.contactPhone,
    this.contactUrl,
    this.createdAt,
    this.createdBy,
    this.detentionFreeHours,
    this.id,
    required this.isCarrier,
    required this.isCustomer,
    required this.isVendor,
    required this.name,
    this.receivingReportEmail,
    this.updatedAt,
    this.updatedBy,
  });

  factory CompanyDto.fromJson(Map<String, dynamic> json) => CompanyDto(
        active: json['active'] == null ? null : json['active'] as bool,
        address: json['address'] == null ? null : AddressDto.fromJson(json['address'] as Map<String, dynamic>),
        addressId: json['addressId'] == null ? null : (json['addressId'] as num).toInt(),
        contactEmail: json['contactEmail'] == null ? null : json['contactEmail'] as String,
        contactFax: json['contactFax'] == null ? null : json['contactFax'] as String,
        contactName: json['contactName'] == null ? null : json['contactName'] as String,
        contactPhone: json['contactPhone'] == null ? null : json['contactPhone'] as String,
        contactUrl: json['contactUrl'] == null ? null : json['contactUrl'] as String,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        detentionFreeHours: json['detentionFreeHours'] == null ? null : (json['detentionFreeHours'] as num).toInt(),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        isCarrier: json['isCarrier'] as bool,
        isCustomer: json['isCustomer'] as bool,
        isVendor: json['isVendor'] as bool,
        name: json['name'] as String,
        receivingReportEmail: json['receivingReportEmail'] == null ? null : json['receivingReportEmail'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (address != null) 'address': address?.toJson(),
        if (addressId != null) 'addressId': addressId,
        if (contactEmail != null) 'contactEmail': contactEmail,
        if (contactFax != null) 'contactFax': contactFax,
        if (contactName != null) 'contactName': contactName,
        if (contactPhone != null) 'contactPhone': contactPhone,
        if (contactUrl != null) 'contactUrl': contactUrl,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        if (detentionFreeHours != null) 'detentionFreeHours': detentionFreeHours,
        if (id != null) 'id': id,
        'isCarrier': isCarrier,
        'isCustomer': isCustomer,
        'isVendor': isVendor,
        'name': name,
        if (receivingReportEmail != null) 'receivingReportEmail': receivingReportEmail,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
      };
}

/// Scanning the destination of a yard move.
class ConfirmMoveDto {
  /// The destination's scan code (or its name)
  final String scanCode;

  const ConfirmMoveDto({
    required this.scanCode,
  });

  factory ConfirmMoveDto.fromJson(Map<String, dynamic> json) => ConfirmMoveDto(
        scanCode: json['scanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'scanCode': scanCode,
      };
}

/// Confirming a move task: scan where it went.
class ConfirmMoveTaskDto {
  /// Less than the task's quantity when that is all there was
  final int? qty;
  /// For serialized items: the serials moved
  final List<String>? serials;
  final String? toPalletScanCode;
  final String toStorageScanCode;

  const ConfirmMoveTaskDto({
    this.qty,
    this.serials,
    this.toPalletScanCode,
    required this.toStorageScanCode,
  });

  factory ConfirmMoveTaskDto.fromJson(Map<String, dynamic> json) => ConfirmMoveTaskDto(
        qty: json['qty'] == null ? null : (json['qty'] as num).toInt(),
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        toPalletScanCode: json['toPalletScanCode'] == null ? null : json['toPalletScanCode'] as String,
        toStorageScanCode: json['toStorageScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (qty != null) 'qty': qty,
        if (serials != null) 'serials': serials,
        if (toPalletScanCode != null) 'toPalletScanCode': toPalletScanCode,
        'toStorageScanCode': toStorageScanCode,
      };
}

/// The outbound pallet a pick goes onto.
class ConfirmPickDto {
  /// Scan code of the outbound pallet; a new code builds a new pallet on the load
  final String palletScanCode;
  /// For a serialized item (design.md §16.8): one serial per unit
  final List<String>? serials;

  const ConfirmPickDto({
    required this.palletScanCode,
    this.serials,
  });

  factory ConfirmPickDto.fromJson(Map<String, dynamic> json) => ConfirmPickDto(
        palletScanCode: json['palletScanCode'] as String,
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
      );

  Map<String, dynamic> toJson() => {
        'palletScanCode': palletScanCode,
        if (serials != null) 'serials': serials,
      };
}

/// What the worker scanned to finish a task. PICK: `locationScan`, `itemScan` and `toScanCode`.
/// MOVE and REPLENISH: `toStorageScanCode` (and `toPalletScanCode` to move onto a pallet).
class ConfirmTaskBody {
  /// PICK: the SKU, a GTIN of the item, or the lot's code
  final String? itemScan;
  /// PICK: the location's scan code (or the pallet's, for stock not yet put away)
  final String? locationScan;
  /// Base units. PICK: the full quantity (report a short pick otherwise); MOVE: less when that
  /// was all there was. Default: all.
  final int? qty;
  /// For a serialized item: one serial per unit
  final List<String>? serials;
  /// MOVE and REPLENISH: the pallet the stock went onto
  final String? toPalletScanCode;
  /// PICK: the outbound pallet or tote the pick goes onto
  final String? toScanCode;
  /// MOVE and REPLENISH: where the stock went
  final String? toStorageScanCode;

  const ConfirmTaskBody({
    this.itemScan,
    this.locationScan,
    this.qty,
    this.serials,
    this.toPalletScanCode,
    this.toScanCode,
    this.toStorageScanCode,
  });

  factory ConfirmTaskBody.fromJson(Map<String, dynamic> json) => ConfirmTaskBody(
        itemScan: json['itemScan'] == null ? null : json['itemScan'] as String,
        locationScan: json['locationScan'] == null ? null : json['locationScan'] as String,
        qty: json['qty'] == null ? null : (json['qty'] as num).toInt(),
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        toPalletScanCode: json['toPalletScanCode'] == null ? null : json['toPalletScanCode'] as String,
        toScanCode: json['toScanCode'] == null ? null : json['toScanCode'] as String,
        toStorageScanCode: json['toStorageScanCode'] == null ? null : json['toStorageScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (itemScan != null) 'itemScan': itemScan,
        if (locationScan != null) 'locationScan': locationScan,
        if (qty != null) 'qty': qty,
        if (serials != null) 'serials': serials,
        if (toPalletScanCode != null) 'toPalletScanCode': toPalletScanCode,
        if (toScanCode != null) 'toScanCode': toScanCode,
        if (toStorageScanCode != null) 'toStorageScanCode': toStorageScanCode,
      };
}

/// What the picker scanned.
class ConfirmTaskDto {
  /// The SKU, a GTIN of the item, or the lot's code
  final String itemScan;
  /// The location's scan code (or the pallet's, for stock not yet put away)
  final String locationScan;
  /// Base units picked; must be the full quantity (use a short pick otherwise). Default: all.
  final int? qty;
  /// For a serialized item (design.md §16.8): one serial per unit
  final List<String>? serials;
  /// The outbound pallet or tote the pick goes onto
  final String toScanCode;

  const ConfirmTaskDto({
    required this.itemScan,
    required this.locationScan,
    this.qty,
    this.serials,
    required this.toScanCode,
  });

  factory ConfirmTaskDto.fromJson(Map<String, dynamic> json) => ConfirmTaskDto(
        itemScan: json['itemScan'] as String,
        locationScan: json['locationScan'] as String,
        qty: json['qty'] == null ? null : (json['qty'] as num).toInt(),
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        toScanCode: json['toScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'itemScan': itemScan,
        'locationScan': locationScan,
        if (qty != null) 'qty': qty,
        if (serials != null) 'serials': serials,
        'toScanCode': toScanCode,
      };
}

/// A finished task.
class ConfirmedTask {
  final MoveTask? move;
  final MoveResult? moved;
  final Pick? pick;
  /// PICK: every pick made, the task's and for a BATCH task those of its group
  final List<Pick> picks;
  final Task task;

  const ConfirmedTask({
    this.move,
    this.moved,
    this.pick,
    required this.picks,
    required this.task,
  });

  factory ConfirmedTask.fromJson(Map<String, dynamic> json) => ConfirmedTask(
        move: json['move'] == null ? null : MoveTask.fromJson(json['move'] as Map<String, dynamic>),
        moved: json['moved'] == null ? null : MoveResult.fromJson(json['moved'] as Map<String, dynamic>),
        pick: json['pick'] == null ? null : Pick.fromJson(json['pick'] as Map<String, dynamic>),
        picks: (json['picks'] as List<dynamic>).map((e) => Pick.fromJson(e as Map<String, dynamic>)).toList(),
        task: Task.fromJson(json['task'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        if (move != null) 'move': move?.toJson(),
        if (moved != null) 'moved': moved?.toJson(),
        if (pick != null) 'pick': pick?.toJson(),
        'picks': picks.map((e) => e.toJson()).toList(),
        'task': task.toJson(),
      };
}

class ContainerLot {
  final String? lotCode;
  final int lotId;
  final int qty;
  final String sku;
  final String status;
  final int? storageId;

  const ContainerLot({
    this.lotCode,
    required this.lotId,
    required this.qty,
    required this.sku,
    required this.status,
    this.storageId,
  });

  factory ContainerLot.fromJson(Map<String, dynamic> json) => ContainerLot(
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
        status: json['status'] as String,
        storageId: json['storageId'] == null ? null : (json['storageId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        'qty': qty,
        'sku': sku,
        'status': status,
        if (storageId != null) 'storageId': storageId,
      };
}

/// A container and what is in it.
class ContainerView {
  final List<ContainerView> children;
  /// PALLET, CASE, TOTE or CARTON
  final String containerType;
  final int id;
  final int? loadId;
  final List<ContainerLot> lots;
  final String lpn;
  final int? parentId;
  final String? parentLpn;
  /// EMPTY, or the status of its stock (MIXED when its lots differ)
  final String status;
  /// Where its stock is, when stored
  final int? storageId;
  final String? storageName;
  /// Base units in it, with the containers in it
  final int totalQty;
  final int? warehouseId;

  const ContainerView({
    required this.children,
    required this.containerType,
    required this.id,
    this.loadId,
    required this.lots,
    required this.lpn,
    this.parentId,
    this.parentLpn,
    required this.status,
    this.storageId,
    this.storageName,
    required this.totalQty,
    this.warehouseId,
  });

  factory ContainerView.fromJson(Map<String, dynamic> json) => ContainerView(
        children: (json['children'] as List<dynamic>).map((e) => ContainerView.fromJson(e as Map<String, dynamic>)).toList(),
        containerType: json['containerType'] as String,
        id: (json['id'] as num).toInt(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        lots: (json['lots'] as List<dynamic>).map((e) => ContainerLot.fromJson(e as Map<String, dynamic>)).toList(),
        lpn: json['lpn'] as String,
        parentId: json['parentId'] == null ? null : (json['parentId'] as num).toInt(),
        parentLpn: json['parentLpn'] == null ? null : json['parentLpn'] as String,
        status: json['status'] as String,
        storageId: json['storageId'] == null ? null : (json['storageId'] as num).toInt(),
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
        totalQty: (json['totalQty'] as num).toInt(),
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'children': children.map((e) => e.toJson()).toList(),
        'containerType': containerType,
        'id': id,
        if (loadId != null) 'loadId': loadId,
        'lots': lots.map((e) => e.toJson()).toList(),
        'lpn': lpn,
        if (parentId != null) 'parentId': parentId,
        if (parentLpn != null) 'parentLpn': parentLpn,
        'status': status,
        if (storageId != null) 'storageId': storageId,
        if (storageName != null) 'storageName': storageName,
        'totalQty': totalQty,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// Copies one week's shift assignments onto another.
class CopyWeekDto {
  /// The first day of the week to copy
  final String fromDate;
  /// The first day of the week to copy onto
  final String toDate;
  /// 0 for every warehouse
  final int? warehouseId;

  const CopyWeekDto({
    required this.fromDate,
    required this.toDate,
    this.warehouseId,
  });

  factory CopyWeekDto.fromJson(Map<String, dynamic> json) => CopyWeekDto(
        fromDate: json['fromDate'] as String,
        toDate: json['toDate'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'fromDate': fromDate,
        'toDate': toDate,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

class CopyWeekResponse {
  /// How many assignments were copied
  final int copied;

  const CopyWeekResponse({
    required this.copied,
  });

  factory CopyWeekResponse.fromJson(Map<String, dynamic> json) => CopyWeekResponse(
        copied: (json['copied'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'copied': copied,
      };
}

class CostOfGoodsShipped {
  final List<CogsRow> rows;
  final double totalCost;
  final int totalQty;
  final double totalReturnedCost;
  final int totalReturnedQty;

  const CostOfGoodsShipped({
    required this.rows,
    required this.totalCost,
    required this.totalQty,
    required this.totalReturnedCost,
    required this.totalReturnedQty,
  });

  factory CostOfGoodsShipped.fromJson(Map<String, dynamic> json) => CostOfGoodsShipped(
        rows: (json['rows'] as List<dynamic>).map((e) => CogsRow.fromJson(e as Map<String, dynamic>)).toList(),
        totalCost: (json['totalCost'] as num).toDouble(),
        totalQty: (json['totalQty'] as num).toInt(),
        totalReturnedCost: (json['totalReturnedCost'] as num).toDouble(),
        totalReturnedQty: (json['totalReturnedQty'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'rows': rows.map((e) => e.toJson()).toList(),
        'totalCost': totalCost,
        'totalQty': totalQty,
        'totalReturnedCost': totalReturnedCost,
        'totalReturnedQty': totalReturnedQty,
      };
}

/// One counted lot.
class CountedLotDto {
  /// In `uom`, or the item's base unit
  final int countedQty;
  final int lotId;
  /// For items tracked by serial from receipt (FULL), when the count is off: the serials of
  /// the units found. Ignored when the count matches.
  final List<String>? serials;
  /// The unit counted in (e.g. CS); absent means the base unit
  final String? uom;

  const CountedLotDto({
    required this.countedQty,
    required this.lotId,
    this.serials,
    this.uom,
  });

  factory CountedLotDto.fromJson(Map<String, dynamic> json) => CountedLotDto(
        countedQty: (json['countedQty'] as num).toInt(),
        lotId: (json['lotId'] as num).toInt(),
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        uom: json['uom'] == null ? null : json['uom'] as String,
      );

  Map<String, dynamic> toJson() => {
        'countedQty': countedQty,
        'lotId': lotId,
        if (serials != null) 'serials': serials,
        if (uom != null) 'uom': uom,
      };
}

/// How much of what slotting needs is known.
class Coverage {
  /// MAP or SEQUENCE
  final String costMode;
  /// Whether the warehouse has a velocity run (E1) to slot by
  final bool hasVelocity;
  /// Items stocked here, and how many of them have a unit size and weight
  final int items;
  final int itemsWithSize;
  final int itemsWithWeight;
  final List<LocationCost> locationCosts;
  final int locations;
  final int locationsWithCost;
  final int locationsWithHeight;
  final int locationsWithSize;
  final int pickFaces;
  final SlotSettings settings;
  final int warehouseId;

  const Coverage({
    required this.costMode,
    required this.hasVelocity,
    required this.items,
    required this.itemsWithSize,
    required this.itemsWithWeight,
    required this.locationCosts,
    required this.locations,
    required this.locationsWithCost,
    required this.locationsWithHeight,
    required this.locationsWithSize,
    required this.pickFaces,
    required this.settings,
    required this.warehouseId,
  });

  factory Coverage.fromJson(Map<String, dynamic> json) => Coverage(
        costMode: json['costMode'] as String,
        hasVelocity: json['hasVelocity'] as bool,
        items: (json['items'] as num).toInt(),
        itemsWithSize: (json['itemsWithSize'] as num).toInt(),
        itemsWithWeight: (json['itemsWithWeight'] as num).toInt(),
        locationCosts: (json['locationCosts'] as List<dynamic>).map((e) => LocationCost.fromJson(e as Map<String, dynamic>)).toList(),
        locations: (json['locations'] as num).toInt(),
        locationsWithCost: (json['locationsWithCost'] as num).toInt(),
        locationsWithHeight: (json['locationsWithHeight'] as num).toInt(),
        locationsWithSize: (json['locationsWithSize'] as num).toInt(),
        pickFaces: (json['pickFaces'] as num).toInt(),
        settings: SlotSettings.fromJson(json['settings'] as Map<String, dynamic>),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'costMode': costMode,
        'hasVelocity': hasVelocity,
        'items': items,
        'itemsWithSize': itemsWithSize,
        'itemsWithWeight': itemsWithWeight,
        'locationCosts': locationCosts.map((e) => e.toJson()).toList(),
        'locations': locations,
        'locationsWithCost': locationsWithCost,
        'locationsWithHeight': locationsWithHeight,
        'locationsWithSize': locationsWithSize,
        'pickFaces': pickFaces,
        'settings': settings.toJson(),
        'warehouseId': warehouseId,
      };
}

class CreateLoadDto {
  /// What a shipping load must carry; its pallets are built by picking
  final List<LoadLineDto>? lines;
  final LoadDto load;
  /// A receiving load's pallets and their lots
  final List<PalletDto>? pallets;

  const CreateLoadDto({
    this.lines,
    required this.load,
    this.pallets,
  });

  factory CreateLoadDto.fromJson(Map<String, dynamic> json) => CreateLoadDto(
        lines: json['lines'] == null ? null : (json['lines'] as List<dynamic>).map((e) => LoadLineDto.fromJson(e as Map<String, dynamic>)).toList(),
        load: LoadDto.fromJson(json['load'] as Map<String, dynamic>),
        pallets: json['pallets'] == null ? null : (json['pallets'] as List<dynamic>).map((e) => PalletDto.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        if (lines != null) 'lines': lines?.map((e) => e.toJson()).toList(),
        'load': load.toJson(),
        if (pallets != null) 'pallets': pallets?.map((e) => e.toJson()).toList(),
      };
}

class CreateLoadResponseDto {
  final int? dockId;
  final int id;
  final String message;

  const CreateLoadResponseDto({
    this.dockId,
    required this.id,
    required this.message,
  });

  factory CreateLoadResponseDto.fromJson(Map<String, dynamic> json) => CreateLoadResponseDto(
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        message: json['message'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (dockId != null) 'dockId': dockId,
        'id': id,
        'message': message,
      };
}

class CreatePinLoginRequestDto {
  final String badgeCode;
  final String badgePin;
  final String deviceId;

  const CreatePinLoginRequestDto({
    required this.badgeCode,
    required this.badgePin,
    required this.deviceId,
  });

  factory CreatePinLoginRequestDto.fromJson(Map<String, dynamic> json) => CreatePinLoginRequestDto(
        badgeCode: json['badgeCode'] as String,
        badgePin: json['badgePin'] as String,
        deviceId: json['deviceId'] as String,
      );

  Map<String, dynamic> toJson() => {
        'badgeCode': badgeCode,
        'badgePin': badgePin,
        'deviceId': deviceId,
      };
}

class CreateResponseDto {
  /// The id of the created resource
  final int id;
  /// A user friendly message to display to the user
  final String message;

  const CreateResponseDto({
    required this.id,
    required this.message,
  });

  factory CreateResponseDto.fromJson(Map<String, dynamic> json) => CreateResponseDto(
        id: (json['id'] as num).toInt(),
        message: json['message'] as String,
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        'message': message,
      };
}

class CreateWarehouseDto {
  /// The name of the warehouse to be created
  final String name;

  const CreateWarehouseDto({
    required this.name,
  });

  factory CreateWarehouseDto.fromJson(Map<String, dynamic> json) => CreateWarehouseDto(
        name: json['name'] as String,
      );

  Map<String, dynamic> toJson() => {
        'name': name,
      };
}

/// A created key: the only time the key itself is returned.
class CreatedApiKey {
  final int id;
  final String key;
  final String message;

  const CreatedApiKey({
    required this.id,
    required this.key,
    required this.message,
  });

  factory CreatedApiKey.fromJson(Map<String, dynamic> json) => CreatedApiKey(
        id: (json['id'] as num).toInt(),
        key: json['key'] as String,
        message: json['message'] as String,
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        'key': key,
        'message': message,
      };
}

class CreatedTenant {
  /// Whether the invitation was emailed (needs SMTP_URL)
  final bool emailed;
  /// The first admin's page to set a password (`/invite/<token>?tenant=<code>`). Shown once.
  final String invitePath;
  final TenantInfo tenant;

  const CreatedTenant({
    required this.emailed,
    required this.invitePath,
    required this.tenant,
  });

  factory CreatedTenant.fromJson(Map<String, dynamic> json) => CreatedTenant(
        emailed: json['emailed'] as bool,
        invitePath: json['invitePath'] as String,
        tenant: TenantInfo.fromJson(json['tenant'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'emailed': emailed,
        'invitePath': invitePath,
        'tenant': tenant.toJson(),
      };
}

/// A created webhook, with its signing secret: shown once.
class CreatedWebhook {
  final int id;
  final String message;
  final String secret;

  const CreatedWebhook({
    required this.id,
    required this.message,
    required this.secret,
  });

  factory CreatedWebhook.fromJson(Map<String, dynamic> json) => CreatedWebhook(
        id: (json['id'] as num).toInt(),
        message: json['message'] as String,
        secret: json['secret'] as String,
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        'message': message,
        'secret': secret,
      };
}

class CrossDockDto {
  /// The lane it was put in; default: the suggested one
  final String? storageScanCode;

  const CrossDockDto({
    this.storageScanCode,
  });

  factory CrossDockDto.fromJson(Map<String, dynamic> json) => CrossDockDto(
        storageScanCode: json['storageScanCode'] == null ? null : json['storageScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (storageScanCode != null) 'storageScanCode': storageScanCode,
      };
}

/// A part of a received lot that goes to a load line.
class CrossDockMove {
  /// The outbound load's dock, if it has one
  final String? dockName;
  final int loadId;
  final int loadLineId;
  final String? loadReference;
  final int lotId;
  final int orderLineId;
  final String orderNumber;
  final int qty;
  final String sku;

  const CrossDockMove({
    this.dockName,
    required this.loadId,
    required this.loadLineId,
    this.loadReference,
    required this.lotId,
    required this.orderLineId,
    required this.orderNumber,
    required this.qty,
    required this.sku,
  });

  factory CrossDockMove.fromJson(Map<String, dynamic> json) => CrossDockMove(
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        loadId: (json['loadId'] as num).toInt(),
        loadLineId: (json['loadLineId'] as num).toInt(),
        loadReference: json['loadReference'] == null ? null : json['loadReference'] as String,
        lotId: (json['lotId'] as num).toInt(),
        orderLineId: (json['orderLineId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (dockName != null) 'dockName': dockName,
        'loadId': loadId,
        'loadLineId': loadLineId,
        if (loadReference != null) 'loadReference': loadReference,
        'lotId': lotId,
        'orderLineId': orderLineId,
        'orderNumber': orderNumber,
        'qty': qty,
        'sku': sku,
      };
}

/// Where a received pallet's needed stock should go instead of storage.
class CrossDockPlan {
  final StorageLocation lane;
  final List<CrossDockMove> moves;
  /// Units going to the lane
  final int qty;
  /// Units left on the pallet for normal putaway; 0 when the whole pallet goes
  final int remainder;
  /// For the handheld, e.g. "Cross-dock 10 to XD-1 for order SO-1 (load OUT-5, Door 4)"
  final String summary;

  const CrossDockPlan({
    required this.lane,
    required this.moves,
    required this.qty,
    required this.remainder,
    required this.summary,
  });

  factory CrossDockPlan.fromJson(Map<String, dynamic> json) => CrossDockPlan(
        lane: StorageLocation.fromJson(json['lane'] as Map<String, dynamic>),
        moves: (json['moves'] as List<dynamic>).map((e) => CrossDockMove.fromJson(e as Map<String, dynamic>)).toList(),
        qty: (json['qty'] as num).toInt(),
        remainder: (json['remainder'] as num).toInt(),
        summary: json['summary'] as String,
      );

  Map<String, dynamic> toJson() => {
        'lane': lane.toJson(),
        'moves': moves.map((e) => e.toJson()).toList(),
        'qty': qty,
        'remainder': remainder,
        'summary': summary,
      };
}

class CrossDockResult {
  /// The pallet now in the lane: the received one, or a new one split off it
  final int lanePalletId;
  final String lanePalletScanCode;
  /// The picks made from the lane
  final List<int> pickIds;
  final CrossDockPlan plan;

  const CrossDockResult({
    required this.lanePalletId,
    required this.lanePalletScanCode,
    required this.pickIds,
    required this.plan,
  });

  factory CrossDockResult.fromJson(Map<String, dynamic> json) => CrossDockResult(
        lanePalletId: (json['lanePalletId'] as num).toInt(),
        lanePalletScanCode: json['lanePalletScanCode'] as String,
        pickIds: (json['pickIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        plan: CrossDockPlan.fromJson(json['plan'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'lanePalletId': lanePalletId,
        'lanePalletScanCode': lanePalletScanCode,
        'pickIds': pickIds,
        'plan': plan.toJson(),
      };
}

/// A cycle count of one location.
class CycleCount {
  final DateTime? countedAt;
  final int? countedBy;
  final String? countedByName;
  final int id;
  final String? notes;
  /// YYYY-MM-DD
  final String scheduledFor;
  /// PENDING, COUNTED or CANCELLED
  final String status;
  final int storageId;
  final String storageName;
  final String storageScanCode;
  /// Lots whose counted quantity differs from the expected one (0 until counted)
  final int variances;
  final int warehouseId;

  const CycleCount({
    this.countedAt,
    this.countedBy,
    this.countedByName,
    required this.id,
    this.notes,
    required this.scheduledFor,
    required this.status,
    required this.storageId,
    required this.storageName,
    required this.storageScanCode,
    required this.variances,
    required this.warehouseId,
  });

  factory CycleCount.fromJson(Map<String, dynamic> json) => CycleCount(
        countedAt: json['countedAt'] == null ? null : DateTime.parse(json['countedAt'] as String),
        countedBy: json['countedBy'] == null ? null : (json['countedBy'] as num).toInt(),
        countedByName: json['countedByName'] == null ? null : json['countedByName'] as String,
        id: (json['id'] as num).toInt(),
        notes: json['notes'] == null ? null : json['notes'] as String,
        scheduledFor: json['scheduledFor'] as String,
        status: json['status'] as String,
        storageId: (json['storageId'] as num).toInt(),
        storageName: json['storageName'] as String,
        storageScanCode: json['storageScanCode'] as String,
        variances: (json['variances'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (countedAt != null) 'countedAt': countedAt?.toUtc().toIso8601String(),
        if (countedBy != null) 'countedBy': countedBy,
        if (countedByName != null) 'countedByName': countedByName,
        'id': id,
        if (notes != null) 'notes': notes,
        'scheduledFor': scheduledFor,
        'status': status,
        'storageId': storageId,
        'storageName': storageName,
        'storageScanCode': storageScanCode,
        'variances': variances,
        'warehouseId': warehouseId,
      };
}

/// A count with its lines.
class CycleCountDetail {
  final DateTime? countedAt;
  final int? countedBy;
  final String? countedByName;
  final int id;
  final List<CycleCountLine> lines;
  final String? notes;
  /// YYYY-MM-DD
  final String scheduledFor;
  /// PENDING, COUNTED or CANCELLED
  final String status;
  final int storageId;
  final String storageName;
  final String storageScanCode;
  /// Lots whose counted quantity differs from the expected one (0 until counted)
  final int variances;
  final int warehouseId;

  const CycleCountDetail({
    this.countedAt,
    this.countedBy,
    this.countedByName,
    required this.id,
    required this.lines,
    this.notes,
    required this.scheduledFor,
    required this.status,
    required this.storageId,
    required this.storageName,
    required this.storageScanCode,
    required this.variances,
    required this.warehouseId,
  });

  factory CycleCountDetail.fromJson(Map<String, dynamic> json) => CycleCountDetail(
        countedAt: json['countedAt'] == null ? null : DateTime.parse(json['countedAt'] as String),
        countedBy: json['countedBy'] == null ? null : (json['countedBy'] as num).toInt(),
        countedByName: json['countedByName'] == null ? null : json['countedByName'] as String,
        id: (json['id'] as num).toInt(),
        lines: (json['lines'] as List<dynamic>).map((e) => CycleCountLine.fromJson(e as Map<String, dynamic>)).toList(),
        notes: json['notes'] == null ? null : json['notes'] as String,
        scheduledFor: json['scheduledFor'] as String,
        status: json['status'] as String,
        storageId: (json['storageId'] as num).toInt(),
        storageName: json['storageName'] as String,
        storageScanCode: json['storageScanCode'] as String,
        variances: (json['variances'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (countedAt != null) 'countedAt': countedAt?.toUtc().toIso8601String(),
        if (countedBy != null) 'countedBy': countedBy,
        if (countedByName != null) 'countedByName': countedByName,
        'id': id,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (notes != null) 'notes': notes,
        'scheduledFor': scheduledFor,
        'status': status,
        'storageId': storageId,
        'storageName': storageName,
        'storageScanCode': storageScanCode,
        'variances': variances,
        'warehouseId': warehouseId,
      };
}

class CycleCountKpis {
  /// Pending counts scheduled for today or earlier
  final int due;
  final int pending;

  const CycleCountKpis({
    required this.due,
    required this.pending,
  });

  factory CycleCountKpis.fromJson(Map<String, dynamic> json) => CycleCountKpis(
        due: (json['due'] as num).toInt(),
        pending: (json['pending'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'due': due,
        'pending': pending,
      };
}

/// One lot in a count.
class CycleCountLine {
  /// `None` until the count is submitted
  final int? countedQty;
  final int expectedQty;
  final int lotId;
  final String? lotScanCode;
  final String? name;
  final String? palletScanCode;
  /// The item's serial tracking: NONE, OUTBOUND or FULL
  final String serialTracking;
  /// The serials found, when given
  final List<String> serials;
  /// How many serials the lot has in stock now. A FULL lot needs the serials found in it when
  /// it is counted over, or below this.
  final int serialsOnHand;
  final String sku;

  const CycleCountLine({
    this.countedQty,
    required this.expectedQty,
    required this.lotId,
    this.lotScanCode,
    this.name,
    this.palletScanCode,
    required this.serialTracking,
    required this.serials,
    required this.serialsOnHand,
    required this.sku,
  });

  factory CycleCountLine.fromJson(Map<String, dynamic> json) => CycleCountLine(
        countedQty: json['countedQty'] == null ? null : (json['countedQty'] as num).toInt(),
        expectedQty: (json['expectedQty'] as num).toInt(),
        lotId: (json['lotId'] as num).toInt(),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        name: json['name'] == null ? null : json['name'] as String,
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        serialTracking: json['serialTracking'] as String,
        serials: (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        serialsOnHand: (json['serialsOnHand'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (countedQty != null) 'countedQty': countedQty,
        'expectedQty': expectedQty,
        'lotId': lotId,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        if (name != null) 'name': name,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'serialTracking': serialTracking,
        'serials': serials,
        'serialsOnHand': serialsOnHand,
        'sku': sku,
      };
}

class Dashboard {
  final CycleCountKpis cycleCounts;
  final DockKpis docks;
  final ExceptionKpis exceptions;
  final LoadKpis inbound;
  final InventoryKpis inventory;
  final LoadKpis outbound;
  /// The latest open exceptions
  final List<RecentException> recentExceptions;
  final ReturnKpis returns;
  /// Open tasks of each kind that has any
  final List<TaskKindKpis> tasks;
  /// The next open loads, soonest first
  final List<UpcomingLoad> upcomingLoads;
  final int warehouseId;
  final WorkerKpis workers;

  const Dashboard({
    required this.cycleCounts,
    required this.docks,
    required this.exceptions,
    required this.inbound,
    required this.inventory,
    required this.outbound,
    required this.recentExceptions,
    required this.returns,
    required this.tasks,
    required this.upcomingLoads,
    required this.warehouseId,
    required this.workers,
  });

  factory Dashboard.fromJson(Map<String, dynamic> json) => Dashboard(
        cycleCounts: CycleCountKpis.fromJson(json['cycleCounts'] as Map<String, dynamic>),
        docks: DockKpis.fromJson(json['docks'] as Map<String, dynamic>),
        exceptions: ExceptionKpis.fromJson(json['exceptions'] as Map<String, dynamic>),
        inbound: LoadKpis.fromJson(json['inbound'] as Map<String, dynamic>),
        inventory: InventoryKpis.fromJson(json['inventory'] as Map<String, dynamic>),
        outbound: LoadKpis.fromJson(json['outbound'] as Map<String, dynamic>),
        recentExceptions: (json['recentExceptions'] as List<dynamic>).map((e) => RecentException.fromJson(e as Map<String, dynamic>)).toList(),
        returns: ReturnKpis.fromJson(json['returns'] as Map<String, dynamic>),
        tasks: (json['tasks'] as List<dynamic>).map((e) => TaskKindKpis.fromJson(e as Map<String, dynamic>)).toList(),
        upcomingLoads: (json['upcomingLoads'] as List<dynamic>).map((e) => UpcomingLoad.fromJson(e as Map<String, dynamic>)).toList(),
        warehouseId: (json['warehouseId'] as num).toInt(),
        workers: WorkerKpis.fromJson(json['workers'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'cycleCounts': cycleCounts.toJson(),
        'docks': docks.toJson(),
        'exceptions': exceptions.toJson(),
        'inbound': inbound.toJson(),
        'inventory': inventory.toJson(),
        'outbound': outbound.toJson(),
        'recentExceptions': recentExceptions.map((e) => e.toJson()).toList(),
        'returns': returns.toJson(),
        'tasks': tasks.map((e) => e.toJson()).toList(),
        'upcomingLoads': upcomingLoads.map((e) => e.toJson()).toList(),
        'warehouseId': warehouseId,
        'workers': workers.toJson(),
      };
}

class DecisionDto {
  final String? note;

  const DecisionDto({
    this.note,
  });

  factory DecisionDto.fromJson(Map<String, dynamic> json) => DecisionDto(
        note: json['note'] == null ? null : json['note'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (note != null) 'note': note,
      };
}

/// A parcel the carrier delivered, for the `parcel.delivered` event.
class DeliveredParcel {
  final String? carrier;
  final int cartonId;
  final DateTime? deliveredAt;
  final int orderId;
  final String orderNumber;
  final String? sscc;
  final String? trackingNumber;

  const DeliveredParcel({
    this.carrier,
    required this.cartonId,
    this.deliveredAt,
    required this.orderId,
    required this.orderNumber,
    this.sscc,
    this.trackingNumber,
  });

  factory DeliveredParcel.fromJson(Map<String, dynamic> json) => DeliveredParcel(
        carrier: json['carrier'] == null ? null : json['carrier'] as String,
        cartonId: (json['cartonId'] as num).toInt(),
        deliveredAt: json['deliveredAt'] == null ? null : DateTime.parse(json['deliveredAt'] as String),
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        sscc: json['sscc'] == null ? null : json['sscc'] as String,
        trackingNumber: json['trackingNumber'] == null ? null : json['trackingNumber'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (carrier != null) 'carrier': carrier,
        'cartonId': cartonId,
        if (deliveredAt != null) 'deliveredAt': deliveredAt?.toUtc().toIso8601String(),
        'orderId': orderId,
        'orderNumber': orderNumber,
        if (sscc != null) 'sscc': sscc,
        if (trackingNumber != null) 'trackingNumber': trackingNumber,
      };
}

class Delivery {
  final DateTime? createdAt;
  final String? detail;
  final String event;
  final int id;
  final String status;

  const Delivery({
    this.createdAt,
    this.detail,
    required this.event,
    required this.id,
    required this.status,
  });

  factory Delivery.fromJson(Map<String, dynamic> json) => Delivery(
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        detail: json['detail'] == null ? null : json['detail'] as String,
        event: json['event'] as String,
        id: (json['id'] as num).toInt(),
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (detail != null) 'detail': detail,
        'event': event,
        'id': id,
        'status': status,
      };
}

/// A location the layout would add (or bring back), with its slot.
class DiffAdded {
  final int bay;
  /// Set when a retired location of the same slot comes back
  final int? id;
  final int level;
  final String name;
  final String objectKey;
  final int position;
  final String scanCode;

  const DiffAdded({
    required this.bay,
    this.id,
    required this.level,
    required this.name,
    required this.objectKey,
    required this.position,
    required this.scanCode,
  });

  factory DiffAdded.fromJson(Map<String, dynamic> json) => DiffAdded(
        bay: (json['bay'] as num).toInt(),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        level: (json['level'] as num).toInt(),
        name: json['name'] as String,
        objectKey: json['objectKey'] as String,
        position: (json['position'] as num).toInt(),
        scanCode: json['scanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'bay': bay,
        if (id != null) 'id': id,
        'level': level,
        'name': name,
        'objectKey': objectKey,
        'position': position,
        'scanCode': scanCode,
      };
}

/// A location the layout would change.
class DiffChanged {
  /// The fields that change, e.g. name, scanCode, region, position
  final List<String> fields;
  final int id;
  final String name;

  const DiffChanged({
    required this.fields,
    required this.id,
    required this.name,
  });

  factory DiffChanged.fromJson(Map<String, dynamic> json) => DiffChanged(
        fields: (json['fields'] as List<dynamic>).map((e) => e as String).toList(),
        id: (json['id'] as num).toInt(),
        name: json['name'] as String,
      );

  Map<String, dynamic> toJson() => {
        'fields': fields,
        'id': id,
        'name': name,
      };
}

/// A location the layout would retire, and why it can't be if it is in use.
class DiffRemoved {
  final int id;
  /// Empty when the location can be retired; otherwise e.g. "2 lots", "1 open task"
  final List<String> inUse;
  final String name;

  const DiffRemoved({
    required this.id,
    required this.inUse,
    required this.name,
  });

  factory DiffRemoved.fromJson(Map<String, dynamic> json) => DiffRemoved(
        id: (json['id'] as num).toInt(),
        inUse: (json['inUse'] as List<dynamic>).map((e) => e as String).toList(),
        name: json['name'] as String,
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        'inUse': inUse,
        'name': name,
      };
}

/// A disposition of a returned lot (`POST /returns/dispositions`). Floor work.
class DispositionDto {
  /// Answers to the return rule's checklist, one per item, when a rule applies
  final List<CheckResult>? checklist;
  final List<DispositionLineDto> lines;
  final int lotId;
  final String? note;

  const DispositionDto({
    this.checklist,
    required this.lines,
    required this.lotId,
    this.note,
  });

  factory DispositionDto.fromJson(Map<String, dynamic> json) => DispositionDto(
        checklist: json['checklist'] == null ? null : (json['checklist'] as List<dynamic>).map((e) => CheckResult.fromJson(e as Map<String, dynamic>)).toList(),
        lines: (json['lines'] as List<dynamic>).map((e) => DispositionLineDto.fromJson(e as Map<String, dynamic>)).toList(),
        lotId: (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (checklist != null) 'checklist': checklist?.map((e) => e.toJson()).toList(),
        'lines': lines.map((e) => e.toJson()).toList(),
        'lotId': lotId,
        if (note != null) 'note': note,
      };
}

/// One part of a lot's quantity and what happens to it.
class DispositionLineDto {
  /// RESTOCK, QUARANTINE, REFURBISH, RETURN_TO_VENDOR or DISPOSE
  final String disposition;
  /// RESTOCK: re-SKU to this graded item (one whose gradedFromSku is the lot's SKU)
  final String? gradedSku;
  /// QUARANTINE: DAMAGE (the default) or INVESTIGATION
  final String? holdReason;
  final String? note;
  /// Base units
  final int qty;
  /// For serial-tracked items: the serials of this part (else taken in order)
  final List<String>? serials;
  /// RETURN_TO_VENDOR: the vendor (the item's preferred vendor when left out)
  final int? vendorId;

  const DispositionLineDto({
    required this.disposition,
    this.gradedSku,
    this.holdReason,
    this.note,
    required this.qty,
    this.serials,
    this.vendorId,
  });

  factory DispositionLineDto.fromJson(Map<String, dynamic> json) => DispositionLineDto(
        disposition: json['disposition'] as String,
        gradedSku: json['gradedSku'] == null ? null : json['gradedSku'] as String,
        holdReason: json['holdReason'] == null ? null : json['holdReason'] as String,
        note: json['note'] == null ? null : json['note'] as String,
        qty: (json['qty'] as num).toInt(),
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        vendorId: json['vendorId'] == null ? null : (json['vendorId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'disposition': disposition,
        if (gradedSku != null) 'gradedSku': gradedSku,
        if (holdReason != null) 'holdReason': holdReason,
        if (note != null) 'note': note,
        'qty': qty,
        if (serials != null) 'serials': serials,
        if (vendorId != null) 'vendorId': vendorId,
      };
}

/// What deciding did.
class DispositionResult {
  final List<ReturnDisposition> dispositions;
  /// For restocked parts: where they could be put away (best first)
  final List<PutawaySuggestion> putaway;
  /// The RMA closed because every unit has its disposition
  final bool rmaClosed;

  const DispositionResult({
    required this.dispositions,
    required this.putaway,
    required this.rmaClosed,
  });

  factory DispositionResult.fromJson(Map<String, dynamic> json) => DispositionResult(
        dispositions: (json['dispositions'] as List<dynamic>).map((e) => ReturnDisposition.fromJson(e as Map<String, dynamic>)).toList(),
        putaway: (json['putaway'] as List<dynamic>).map((e) => PutawaySuggestion.fromJson(e as Map<String, dynamic>)).toList(),
        rmaClosed: json['rmaClosed'] as bool,
      );

  Map<String, dynamic> toJson() => {
        'dispositions': dispositions.map((e) => e.toJson()).toList(),
        'putaway': putaway.map((e) => e.toJson()).toList(),
        'rmaClosed': rmaClosed,
      };
}

class Dock {
  final bool? active;
  final DateTime? createdAt;
  final int? createdBy;
  final int id;
  final int? mapHeight;
  final int? mapWidth;
  /// Where the dock is drawn on the warehouse map, in inches from the top-left corner
  final int? mapX;
  final int? mapY;
  final String name;
  final DateTime? updatedAt;
  final int? updatedBy;
  final int warehouseId;

  const Dock({
    this.active,
    this.createdAt,
    this.createdBy,
    required this.id,
    this.mapHeight,
    this.mapWidth,
    this.mapX,
    this.mapY,
    required this.name,
    this.updatedAt,
    this.updatedBy,
    required this.warehouseId,
  });

  factory Dock.fromJson(Map<String, dynamic> json) => Dock(
        active: json['active'] == null ? null : json['active'] as bool,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        mapHeight: json['mapHeight'] == null ? null : (json['mapHeight'] as num).toInt(),
        mapWidth: json['mapWidth'] == null ? null : (json['mapWidth'] as num).toInt(),
        mapX: json['mapX'] == null ? null : (json['mapX'] as num).toInt(),
        mapY: json['mapY'] == null ? null : (json['mapY'] as num).toInt(),
        name: json['name'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'id': id,
        if (mapHeight != null) 'mapHeight': mapHeight,
        if (mapWidth != null) 'mapWidth': mapWidth,
        if (mapX != null) 'mapX': mapX,
        if (mapY != null) 'mapY': mapY,
        'name': name,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'warehouseId': warehouseId,
      };
}

class DockClosure {
  /// 0: every dock
  final int dockId;
  final DateTime endsAt;
  final int id;
  final String? reason;
  final DateTime startsAt;
  final int warehouseId;

  const DockClosure({
    required this.dockId,
    required this.endsAt,
    required this.id,
    this.reason,
    required this.startsAt,
    required this.warehouseId,
  });

  factory DockClosure.fromJson(Map<String, dynamic> json) => DockClosure(
        dockId: (json['dockId'] as num).toInt(),
        endsAt: DateTime.parse(json['endsAt'] as String),
        id: (json['id'] as num).toInt(),
        reason: json['reason'] == null ? null : json['reason'] as String,
        startsAt: DateTime.parse(json['startsAt'] as String),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'dockId': dockId,
        'endsAt': endsAt.toUtc().toIso8601String(),
        'id': id,
        if (reason != null) 'reason': reason,
        'startsAt': startsAt.toUtc().toIso8601String(),
        'warehouseId': warehouseId,
      };
}

class DockClosureDto {
  /// 0 or none: every dock of the warehouse
  final int? dockId;
  final DateTime endsAt;
  final String? reason;
  final DateTime startsAt;

  const DockClosureDto({
    this.dockId,
    required this.endsAt,
    this.reason,
    required this.startsAt,
  });

  factory DockClosureDto.fromJson(Map<String, dynamic> json) => DockClosureDto(
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        endsAt: DateTime.parse(json['endsAt'] as String),
        reason: json['reason'] == null ? null : json['reason'] as String,
        startsAt: DateTime.parse(json['startsAt'] as String),
      );

  Map<String, dynamic> toJson() => {
        if (dockId != null) 'dockId': dockId,
        'endsAt': endsAt.toUtc().toIso8601String(),
        if (reason != null) 'reason': reason,
        'startsAt': startsAt.toUtc().toIso8601String(),
      };
}

class DockDayUse {
  final double bookedHours;
  /// The local day
  final String date;
  final int dockId;
  final String dockName;
  final double openHours;
  /// Booked ÷ open, percent; none when closed all day
  final double? utilization;

  const DockDayUse({
    required this.bookedHours,
    required this.date,
    required this.dockId,
    required this.dockName,
    required this.openHours,
    this.utilization,
  });

  factory DockDayUse.fromJson(Map<String, dynamic> json) => DockDayUse(
        bookedHours: (json['bookedHours'] as num).toDouble(),
        date: json['date'] as String,
        dockId: (json['dockId'] as num).toInt(),
        dockName: json['dockName'] as String,
        openHours: (json['openHours'] as num).toDouble(),
        utilization: json['utilization'] == null ? null : (json['utilization'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'bookedHours': bookedHours,
        'date': date,
        'dockId': dockId,
        'dockName': dockName,
        'openHours': openHours,
        if (utilization != null) 'utilization': utilization,
      };
}

/// A new or changed dock.
class DockDto {
  final int? mapHeight;
  final int? mapWidth;
  final int? mapX;
  final int? mapY;
  /// Up to 12 characters, unique in the warehouse
  final String name;

  const DockDto({
    this.mapHeight,
    this.mapWidth,
    this.mapX,
    this.mapY,
    required this.name,
  });

  factory DockDto.fromJson(Map<String, dynamic> json) => DockDto(
        mapHeight: json['mapHeight'] == null ? null : (json['mapHeight'] as num).toInt(),
        mapWidth: json['mapWidth'] == null ? null : (json['mapWidth'] as num).toInt(),
        mapX: json['mapX'] == null ? null : (json['mapX'] as num).toInt(),
        mapY: json['mapY'] == null ? null : (json['mapY'] as num).toInt(),
        name: json['name'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (mapHeight != null) 'mapHeight': mapHeight,
        if (mapWidth != null) 'mapWidth': mapWidth,
        if (mapX != null) 'mapX': mapX,
        if (mapY != null) 'mapY': mapY,
        'name': name,
      };
}

class DockHours {
  /// HH:MM; at or before `opens` means the next morning
  final String closes;
  /// HH:MM, local time
  final String opens;
  /// 0 = Monday
  final int weekday;

  const DockHours({
    required this.closes,
    required this.opens,
    required this.weekday,
  });

  factory DockHours.fromJson(Map<String, dynamic> json) => DockHours(
        closes: json['closes'] as String,
        opens: json['opens'] as String,
        weekday: (json['weekday'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'closes': closes,
        'opens': opens,
        'weekday': weekday,
      };
}

class DockKpis {
  /// Docks with a load at them (at the dock, unloading or loading)
  final int occupied;
  final int total;
  final int utilizationPct;

  const DockKpis({
    required this.occupied,
    required this.total,
    required this.utilizationPct,
  });

  factory DockKpis.fromJson(Map<String, dynamic> json) => DockKpis(
        occupied: (json['occupied'] as num).toInt(),
        total: (json['total'] as num).toInt(),
        utilizationPct: (json['utilizationPct'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'occupied': occupied,
        'total': total,
        'utilizationPct': utilizationPct,
      };
}

class DockSettings {
  final String direction;
  final int dockId;
  /// None: open around the clock; a weekday missing is closed
  final List<DockHours> hours;
  final String name;

  const DockSettings({
    required this.direction,
    required this.dockId,
    required this.hours,
    required this.name,
  });

  factory DockSettings.fromJson(Map<String, dynamic> json) => DockSettings(
        direction: json['direction'] as String,
        dockId: (json['dockId'] as num).toInt(),
        hours: (json['hours'] as List<dynamic>).map((e) => DockHours.fromJson(e as Map<String, dynamic>)).toList(),
        name: json['name'] as String,
      );

  Map<String, dynamic> toJson() => {
        'direction': direction,
        'dockId': dockId,
        'hours': hours.map((e) => e.toJson()).toList(),
        'name': name,
      };
}

class DockSettingsDto {
  /// INBOUND, OUTBOUND or BOTH
  final String direction;
  /// Empty: open around the clock
  final List<DockHours> hours;

  const DockSettingsDto({
    required this.direction,
    required this.hours,
  });

  factory DockSettingsDto.fromJson(Map<String, dynamic> json) => DockSettingsDto(
        direction: json['direction'] as String,
        hours: (json['hours'] as List<dynamic>).map((e) => DockHours.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'direction': direction,
        'hours': hours.map((e) => e.toJson()).toList(),
      };
}

class DockSlots {
  final String direction;
  final int dockId;
  final String dockName;
  /// Start times that are free for the whole length
  final List<DateTime> slots;

  const DockSlots({
    required this.direction,
    required this.dockId,
    required this.dockName,
    required this.slots,
  });

  factory DockSlots.fromJson(Map<String, dynamic> json) => DockSlots(
        direction: json['direction'] as String,
        dockId: (json['dockId'] as num).toInt(),
        dockName: json['dockName'] as String,
        slots: (json['slots'] as List<dynamic>).map((e) => DateTime.parse(e as String)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'direction': direction,
        'dockId': dockId,
        'dockName': dockName,
        'slots': slots.map((e) => e.toUtc().toIso8601String()).toList(),
      };
}

/// A dock, with how many open loads use it.
class DockView {
  /// INBOUND, OUTBOUND or BOTH (design.md §19.1)
  final String direction;
  final int id;
  /// Dock appointments booked or under way
  final int liveAppointments;
  final int? mapHeight;
  final int? mapWidth;
  final int? mapX;
  final int? mapY;
  final String name;
  /// Loads assigned to the dock that aren't completed or cancelled
  final int openLoads;
  final int warehouseId;

  const DockView({
    required this.direction,
    required this.id,
    required this.liveAppointments,
    this.mapHeight,
    this.mapWidth,
    this.mapX,
    this.mapY,
    required this.name,
    required this.openLoads,
    required this.warehouseId,
  });

  factory DockView.fromJson(Map<String, dynamic> json) => DockView(
        direction: json['direction'] as String,
        id: (json['id'] as num).toInt(),
        liveAppointments: (json['liveAppointments'] as num).toInt(),
        mapHeight: json['mapHeight'] == null ? null : (json['mapHeight'] as num).toInt(),
        mapWidth: json['mapWidth'] == null ? null : (json['mapWidth'] as num).toInt(),
        mapX: json['mapX'] == null ? null : (json['mapX'] as num).toInt(),
        mapY: json['mapY'] == null ? null : (json['mapY'] as num).toInt(),
        name: json['name'] as String,
        openLoads: (json['openLoads'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'direction': direction,
        'id': id,
        'liveAppointments': liveAppointments,
        if (mapHeight != null) 'mapHeight': mapHeight,
        if (mapWidth != null) 'mapWidth': mapWidth,
        if (mapX != null) 'mapX': mapX,
        if (mapY != null) 'mapY': mapY,
        'name': name,
        'openLoads': openLoads,
        'warehouseId': warehouseId,
      };
}

/// A draft's contents, saved in one call.
class DraftDto {
  final int? clearHeight;
  final int floorDepth;
  final int floorWidth;
  final String? note;
  final List<LayoutObject> objects;
  /// The revision the editor loaded; a save from an older one is refused (409)
  final int revision;
  final String units;

  const DraftDto({
    this.clearHeight,
    required this.floorDepth,
    required this.floorWidth,
    this.note,
    required this.objects,
    required this.revision,
    required this.units,
  });

  factory DraftDto.fromJson(Map<String, dynamic> json) => DraftDto(
        clearHeight: json['clearHeight'] == null ? null : (json['clearHeight'] as num).toInt(),
        floorDepth: (json['floorDepth'] as num).toInt(),
        floorWidth: (json['floorWidth'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        objects: (json['objects'] as List<dynamic>).map((e) => LayoutObject.fromJson(e as Map<String, dynamic>)).toList(),
        revision: (json['revision'] as num).toInt(),
        units: json['units'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (clearHeight != null) 'clearHeight': clearHeight,
        'floorDepth': floorDepth,
        'floorWidth': floorWidth,
        if (note != null) 'note': note,
        'objects': objects.map((e) => e.toJson()).toList(),
        'revision': revision,
        'units': units,
      };
}

/// Dwell and detention for one carrier in one month (by arrival, on the warehouse's clock).
class DwellRow {
  final double avgDwellHours;
  final int? carrierCompanyId;
  /// "No carrier" when unknown
  final String carrierName;
  /// Trailers that went past their free time
  final int detained;
  final double detentionHours;
  final double maxDwellHours;
  /// YYYY-MM
  final String month;
  /// Still on site
  final int onSite;
  final int trailers;

  const DwellRow({
    required this.avgDwellHours,
    this.carrierCompanyId,
    required this.carrierName,
    required this.detained,
    required this.detentionHours,
    required this.maxDwellHours,
    required this.month,
    required this.onSite,
    required this.trailers,
  });

  factory DwellRow.fromJson(Map<String, dynamic> json) => DwellRow(
        avgDwellHours: (json['avgDwellHours'] as num).toDouble(),
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        carrierName: json['carrierName'] as String,
        detained: (json['detained'] as num).toInt(),
        detentionHours: (json['detentionHours'] as num).toDouble(),
        maxDwellHours: (json['maxDwellHours'] as num).toDouble(),
        month: json['month'] as String,
        onSite: (json['onSite'] as num).toInt(),
        trailers: (json['trailers'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'avgDwellHours': avgDwellHours,
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        'carrierName': carrierName,
        'detained': detained,
        'detentionHours': detentionHours,
        'maxDwellHours': maxDwellHours,
        'month': month,
        'onSite': onSite,
        'trailers': trailers,
      };
}

class Exception {
  /// METADATA: Active flag
  final bool? active;
  final int code;
  /// METADATA: Created by user id
  final int? createdBy;
  /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  final int id;
  final int level;
  final String message;
  final int? refId;
  final String status;
  /// METADATA: Created at timestamp
  final DateTime? timestamp;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  final int warehouseId;

  const Exception({
    this.active,
    required this.code,
    this.createdBy,
    required this.id,
    required this.level,
    required this.message,
    this.refId,
    required this.status,
    this.timestamp,
    this.updatedAt,
    this.updatedBy,
    required this.warehouseId,
  });

  factory Exception.fromJson(Map<String, dynamic> json) => Exception(
        active: json['active'] == null ? null : json['active'] as bool,
        code: (json['code'] as num).toInt(),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        level: (json['level'] as num).toInt(),
        message: json['message'] as String,
        refId: json['refId'] == null ? null : (json['refId'] as num).toInt(),
        status: json['status'] as String,
        timestamp: json['timestamp'] == null ? null : DateTime.parse(json['timestamp'] as String),
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        'code': code,
        if (createdBy != null) 'createdBy': createdBy,
        'id': id,
        'level': level,
        'message': message,
        if (refId != null) 'refId': refId,
        'status': status,
        if (timestamp != null) 'timestamp': timestamp?.toUtc().toIso8601String(),
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'warehouseId': warehouseId,
      };
}

/// An exception code, for the API (`GET /exceptions/codes`).
class ExceptionCodeInfo {
  final int code;
  final String description;
  final String name;
  /// What `refId` points at: LOT, LOAD, PALLET, ITEM, SHIFT_ASSIGNMENT, DOCK, CYCLE_COUNT, ORDER, WORK_TASK, WAVE, ADJUSTMENT, PICK, HOLD, TRANSFER, APPOINTMENT, TRAILER, TASK, USER, RETURN_ARRIVAL or RECALL
  final String refKind;

  const ExceptionCodeInfo({
    required this.code,
    required this.description,
    required this.name,
    required this.refKind,
  });

  factory ExceptionCodeInfo.fromJson(Map<String, dynamic> json) => ExceptionCodeInfo(
        code: (json['code'] as num).toInt(),
        description: json['description'] as String,
        name: json['name'] as String,
        refKind: json['refKind'] as String,
      );

  Map<String, dynamic> toJson() => {
        'code': code,
        'description': description,
        'name': name,
        'refKind': refKind,
      };
}

class ExceptionDto {
  /// METADATA: Active flag
  final bool? active;
  final int code;
  /// METADATA: Created by user id
  final int? createdBy;
  final int? id;
  final int level;
  final String message;
  final int? refId;
  final String status;
  /// METADATA: Created at timestamp
  final DateTime? timestamp;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  final int warehouseId;

  const ExceptionDto({
    this.active,
    required this.code,
    this.createdBy,
    this.id,
    required this.level,
    required this.message,
    this.refId,
    required this.status,
    this.timestamp,
    this.updatedAt,
    this.updatedBy,
    required this.warehouseId,
  });

  factory ExceptionDto.fromJson(Map<String, dynamic> json) => ExceptionDto(
        active: json['active'] == null ? null : json['active'] as bool,
        code: (json['code'] as num).toInt(),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        level: (json['level'] as num).toInt(),
        message: json['message'] as String,
        refId: json['refId'] == null ? null : (json['refId'] as num).toInt(),
        status: json['status'] as String,
        timestamp: json['timestamp'] == null ? null : DateTime.parse(json['timestamp'] as String),
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        'code': code,
        if (createdBy != null) 'createdBy': createdBy,
        if (id != null) 'id': id,
        'level': level,
        'message': message,
        if (refId != null) 'refId': refId,
        'status': status,
        if (timestamp != null) 'timestamp': timestamp?.toUtc().toIso8601String(),
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'warehouseId': warehouseId,
      };
}

class ExceptionKpis {
  final List<CodeCount> byCode;
  /// Open (NEW) exceptions at level 0
  final int errors;
  /// Open exceptions at level 1
  final int warnings;

  const ExceptionKpis({
    required this.byCode,
    required this.errors,
    required this.warnings,
  });

  factory ExceptionKpis.fromJson(Map<String, dynamic> json) => ExceptionKpis(
        byCode: (json['byCode'] as List<dynamic>).map((e) => CodeCount.fromJson(e as Map<String, dynamic>)).toList(),
        errors: (json['errors'] as num).toInt(),
        warnings: (json['warnings'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'byCode': byCode.map((e) => e.toJson()).toList(),
        'errors': errors,
        'warnings': warnings,
      };
}

/// Stock that arrived but wasn't on the ASN.
class ExtraDto {
  final DateTime? bestBy;
  final String? lotCode;
  final String? note;
  /// The new pallet's scan code; absent makes one (`X-` + load + number)
  final String? palletScanCode;
  /// In the item's base unit
  final int qty;
  /// For items tracked by serial from receipt (FULL): one per unit
  final List<String>? serials;
  final String sku;

  const ExtraDto({
    this.bestBy,
    this.lotCode,
    this.note,
    this.palletScanCode,
    required this.qty,
    this.serials,
    required this.sku,
  });

  factory ExtraDto.fromJson(Map<String, dynamic> json) => ExtraDto(
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        note: json['note'] == null ? null : json['note'] as String,
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        if (lotCode != null) 'lotCode': lotCode,
        if (note != null) 'note': note,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'qty': qty,
        if (serials != null) 'serials': serials,
        'sku': sku,
      };
}

/// The pallet and lot made for unexpected stock.
class ExtraResult {
  final int id;
  final int lotId;
  final int palletId;
  final String palletScanCode;

  const ExtraResult({
    required this.id,
    required this.lotId,
    required this.palletId,
    required this.palletScanCode,
  });

  factory ExtraResult.fromJson(Map<String, dynamic> json) => ExtraResult(
        id: (json['id'] as num).toInt(),
        lotId: (json['lotId'] as num).toInt(),
        palletId: (json['palletId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        'lotId': lotId,
        'palletId': palletId,
        'palletScanCode': palletScanCode,
      };
}

/// A suggested min and max for a pick face, from demand.
class FaceSuggestion {
  final String abcClass;
  final double avgDailyUnits;
  /// The max was lowered to what fits
  final bool capped;
  final int faceId;
  /// Base units that fit in the location, when its size and the unit's are known
  final int? fitsUnits;
  final int maxQty;
  /// Now, in base units
  final int minQty;
  final String sku;
  final int storageId;
  final String storageName;
  /// `avgDailyUnits` × `face_max_days`, rounded up, at most what fits
  final int suggestedMax;
  /// `avgDailyUnits` × `face_min_days`, rounded up
  final int suggestedMin;

  const FaceSuggestion({
    required this.abcClass,
    required this.avgDailyUnits,
    required this.capped,
    required this.faceId,
    this.fitsUnits,
    required this.maxQty,
    required this.minQty,
    required this.sku,
    required this.storageId,
    required this.storageName,
    required this.suggestedMax,
    required this.suggestedMin,
  });

  factory FaceSuggestion.fromJson(Map<String, dynamic> json) => FaceSuggestion(
        abcClass: json['abcClass'] as String,
        avgDailyUnits: (json['avgDailyUnits'] as num).toDouble(),
        capped: json['capped'] as bool,
        faceId: (json['faceId'] as num).toInt(),
        fitsUnits: json['fitsUnits'] == null ? null : (json['fitsUnits'] as num).toInt(),
        maxQty: (json['maxQty'] as num).toInt(),
        minQty: (json['minQty'] as num).toInt(),
        sku: json['sku'] as String,
        storageId: (json['storageId'] as num).toInt(),
        storageName: json['storageName'] as String,
        suggestedMax: (json['suggestedMax'] as num).toInt(),
        suggestedMin: (json['suggestedMin'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'abcClass': abcClass,
        'avgDailyUnits': avgDailyUnits,
        'capped': capped,
        'faceId': faceId,
        if (fitsUnits != null) 'fitsUnits': fitsUnits,
        'maxQty': maxQty,
        'minQty': minQty,
        'sku': sku,
        'storageId': storageId,
        'storageName': storageName,
        'suggestedMax': suggestedMax,
        'suggestedMin': suggestedMin,
      };
}

/// A task the worker finished today.
class FinishedTask {
  final int? actualSeconds;
  final DateTime? finishedAt;
  final int id;
  final String kind;
  final double? standardSeconds;
  final String status;
  final String title;
  final int? units;

  const FinishedTask({
    this.actualSeconds,
    this.finishedAt,
    required this.id,
    required this.kind,
    this.standardSeconds,
    required this.status,
    required this.title,
    this.units,
  });

  factory FinishedTask.fromJson(Map<String, dynamic> json) => FinishedTask(
        actualSeconds: json['actualSeconds'] == null ? null : (json['actualSeconds'] as num).toInt(),
        finishedAt: json['finishedAt'] == null ? null : DateTime.parse(json['finishedAt'] as String),
        id: (json['id'] as num).toInt(),
        kind: json['kind'] as String,
        standardSeconds: json['standardSeconds'] == null ? null : (json['standardSeconds'] as num).toDouble(),
        status: json['status'] as String,
        title: json['title'] as String,
        units: json['units'] == null ? null : (json['units'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (actualSeconds != null) 'actualSeconds': actualSeconds,
        if (finishedAt != null) 'finishedAt': finishedAt?.toUtc().toIso8601String(),
        'id': id,
        'kind': kind,
        if (standardSeconds != null) 'standardSeconds': standardSeconds,
        'status': status,
        'title': title,
        if (units != null) 'units': units,
      };
}

/// Someone who does floor work, and what they are doing.
class FloorWorker {
  /// Clocked in now
  final bool clockedIn;
  final String? currentKind;
  /// When they started (or resumed) it
  final DateTime? currentSince;
  /// The task in progress, if any
  final int? currentTaskId;
  final String? currentTitle;
  final int id;
  /// The kinds they may be given, in their order
  final List<String> kinds;
  final String name;
  /// Tasks claimed or assigned to them, not yet started
  final int queued;
  final String role;
  /// The regions they work; empty: all
  final List<String> zones;

  const FloorWorker({
    required this.clockedIn,
    this.currentKind,
    this.currentSince,
    this.currentTaskId,
    this.currentTitle,
    required this.id,
    required this.kinds,
    required this.name,
    required this.queued,
    required this.role,
    required this.zones,
  });

  factory FloorWorker.fromJson(Map<String, dynamic> json) => FloorWorker(
        clockedIn: json['clockedIn'] as bool,
        currentKind: json['currentKind'] == null ? null : json['currentKind'] as String,
        currentSince: json['currentSince'] == null ? null : DateTime.parse(json['currentSince'] as String),
        currentTaskId: json['currentTaskId'] == null ? null : (json['currentTaskId'] as num).toInt(),
        currentTitle: json['currentTitle'] == null ? null : json['currentTitle'] as String,
        id: (json['id'] as num).toInt(),
        kinds: (json['kinds'] as List<dynamic>).map((e) => e as String).toList(),
        name: json['name'] as String,
        queued: (json['queued'] as num).toInt(),
        role: json['role'] as String,
        zones: (json['zones'] as List<dynamic>).map((e) => e as String).toList(),
      );

  Map<String, dynamic> toJson() => {
        'clockedIn': clockedIn,
        if (currentKind != null) 'currentKind': currentKind,
        if (currentSince != null) 'currentSince': currentSince?.toUtc().toIso8601String(),
        if (currentTaskId != null) 'currentTaskId': currentTaskId,
        if (currentTitle != null) 'currentTitle': currentTitle,
        'id': id,
        'kinds': kinds,
        'name': name,
        'queued': queued,
        'role': role,
        'zones': zones,
      };
}

/// A carrier's free time in the yard.
class FreeHoursDto {
  /// 0 to 72 hours
  final int detentionFreeHours;

  const FreeHoursDto({
    required this.detentionFreeHours,
  });

  factory FreeHoursDto.fromJson(Map<String, dynamic> json) => FreeHoursDto(
        detentionFreeHours: (json['detentionFreeHours'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'detentionFreeHours': detentionFreeHours,
      };
}

class GateVisit {
  final int? carrierCompanyId;
  final String? carrierName;
  final DateTime? checkedInAt;
  final DateTime? checkedOutAt;
  final String containerType;
  final String? driverLicense;
  final String? driverLicenseState;
  final String? driverName;
  final String? driverPhone;
  final int id;
  final List<int> loadIds;
  final String? notes;
  final String? plateNumber;
  final String? sealNumber;
  final String status;
  final String? trailerNumber;
  final int? warehouseId;

  const GateVisit({
    this.carrierCompanyId,
    this.carrierName,
    this.checkedInAt,
    this.checkedOutAt,
    required this.containerType,
    this.driverLicense,
    this.driverLicenseState,
    this.driverName,
    this.driverPhone,
    required this.id,
    required this.loadIds,
    this.notes,
    this.plateNumber,
    this.sealNumber,
    required this.status,
    this.trailerNumber,
    this.warehouseId,
  });

  factory GateVisit.fromJson(Map<String, dynamic> json) => GateVisit(
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        checkedInAt: json['checkedInAt'] == null ? null : DateTime.parse(json['checkedInAt'] as String),
        checkedOutAt: json['checkedOutAt'] == null ? null : DateTime.parse(json['checkedOutAt'] as String),
        containerType: json['containerType'] as String,
        driverLicense: json['driverLicense'] == null ? null : json['driverLicense'] as String,
        driverLicenseState: json['driverLicenseState'] == null ? null : json['driverLicenseState'] as String,
        driverName: json['driverName'] == null ? null : json['driverName'] as String,
        driverPhone: json['driverPhone'] == null ? null : json['driverPhone'] as String,
        id: (json['id'] as num).toInt(),
        loadIds: (json['loadIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        notes: json['notes'] == null ? null : json['notes'] as String,
        plateNumber: json['plateNumber'] == null ? null : json['plateNumber'] as String,
        sealNumber: json['sealNumber'] == null ? null : json['sealNumber'] as String,
        status: json['status'] as String,
        trailerNumber: json['trailerNumber'] == null ? null : json['trailerNumber'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (carrierName != null) 'carrierName': carrierName,
        if (checkedInAt != null) 'checkedInAt': checkedInAt?.toUtc().toIso8601String(),
        if (checkedOutAt != null) 'checkedOutAt': checkedOutAt?.toUtc().toIso8601String(),
        'containerType': containerType,
        if (driverLicense != null) 'driverLicense': driverLicense,
        if (driverLicenseState != null) 'driverLicenseState': driverLicenseState,
        if (driverName != null) 'driverName': driverName,
        if (driverPhone != null) 'driverPhone': driverPhone,
        'id': id,
        'loadIds': loadIds,
        if (notes != null) 'notes': notes,
        if (plateNumber != null) 'plateNumber': plateNumber,
        if (sealNumber != null) 'sealNumber': sealNumber,
        'status': status,
        if (trailerNumber != null) 'trailerNumber': trailerNumber,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// What a scanned GTIN is.
class GtinMatch {
  final String gtin;
  final String name;
  final int qtyInBase;
  final String sku;
  final String uomCode;

  const GtinMatch({
    required this.gtin,
    required this.name,
    required this.qtyInBase,
    required this.sku,
    required this.uomCode,
  });

  factory GtinMatch.fromJson(Map<String, dynamic> json) => GtinMatch(
        gtin: json['gtin'] as String,
        name: json['name'] as String,
        qtyInBase: (json['qtyInBase'] as num).toInt(),
        sku: json['sku'] as String,
        uomCode: json['uomCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'gtin': gtin,
        'name': name,
        'qtyInBase': qtyInBase,
        'sku': sku,
        'uomCode': uomCode,
      };
}

/// One version of a record.
class HistoryEntry {
  /// Who made the change (`updated_by`); 0 = the system
  final int? changedBy;
  final String? changedByName;
  final String? detail;
  /// INSERT, UPDATE or DELETE
  final String operation;
  /// The record's columns after the change (before it, for a delete)
  final String? status;
  final DateTime? versionAt;
  final int versionId;
  final int? warehouseId;

  const HistoryEntry({
    this.changedBy,
    this.changedByName,
    this.detail,
    required this.operation,
    this.status,
    this.versionAt,
    required this.versionId,
    this.warehouseId,
  });

  factory HistoryEntry.fromJson(Map<String, dynamic> json) => HistoryEntry(
        changedBy: json['changedBy'] == null ? null : (json['changedBy'] as num).toInt(),
        changedByName: json['changedByName'] == null ? null : json['changedByName'] as String,
        detail: json['detail'] == null ? null : json['detail'] as String,
        operation: json['operation'] as String,
        status: json['status'] == null ? null : json['status'] as String,
        versionAt: json['versionAt'] == null ? null : DateTime.parse(json['versionAt'] as String),
        versionId: (json['versionId'] as num).toInt(),
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (changedBy != null) 'changedBy': changedBy,
        if (changedByName != null) 'changedByName': changedByName,
        if (detail != null) 'detail': detail,
        'operation': operation,
        if (status != null) 'status': status,
        if (versionAt != null) 'versionAt': versionAt?.toUtc().toIso8601String(),
        'versionId': versionId,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

class Hold {
  /// SKU_DATE_RANGE: BEST_BY or RECEIVED, from and to inclusive
  final String? dateField;
  final String? dateFrom;
  final String? dateTo;
  final int id;
  final String? lotCode;
  /// Lots of stock it covers now (0 once released)
  final int lots;
  final String? note;
  final DateTime placedAt;
  final int placedBy;
  final String? placedByName;
  /// The QC rule that placed it on receipt
  final int? qcRuleId;
  final String reason;
  /// The recall that placed it
  final int? recallId;
  final String? releaseNote;
  final DateTime? releasedAt;
  final String? releasedByName;
  /// The lot, pallet or location id
  final int? scopeId;
  /// What it covers, for people: "Lot L-1", "Location A-01", "SKU 1000 lot 24A"
  final String scopeLabel;
  /// LOT, PALLET, LOCATION, SKU, SKU_LOT_CODE or SKU_DATE_RANGE
  final String scopeType;
  final String? sku;
  /// ACTIVE or RELEASED
  final String status;
  /// Base units it covers now
  final int units;
  /// 0 = every warehouse
  final int warehouseId;

  const Hold({
    this.dateField,
    this.dateFrom,
    this.dateTo,
    required this.id,
    this.lotCode,
    required this.lots,
    this.note,
    required this.placedAt,
    required this.placedBy,
    this.placedByName,
    this.qcRuleId,
    required this.reason,
    this.recallId,
    this.releaseNote,
    this.releasedAt,
    this.releasedByName,
    this.scopeId,
    required this.scopeLabel,
    required this.scopeType,
    this.sku,
    required this.status,
    required this.units,
    required this.warehouseId,
  });

  factory Hold.fromJson(Map<String, dynamic> json) => Hold(
        dateField: json['dateField'] == null ? null : json['dateField'] as String,
        dateFrom: json['dateFrom'] == null ? null : json['dateFrom'] as String,
        dateTo: json['dateTo'] == null ? null : json['dateTo'] as String,
        id: (json['id'] as num).toInt(),
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lots: (json['lots'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        placedAt: DateTime.parse(json['placedAt'] as String),
        placedBy: (json['placedBy'] as num).toInt(),
        placedByName: json['placedByName'] == null ? null : json['placedByName'] as String,
        qcRuleId: json['qcRuleId'] == null ? null : (json['qcRuleId'] as num).toInt(),
        reason: json['reason'] as String,
        recallId: json['recallId'] == null ? null : (json['recallId'] as num).toInt(),
        releaseNote: json['releaseNote'] == null ? null : json['releaseNote'] as String,
        releasedAt: json['releasedAt'] == null ? null : DateTime.parse(json['releasedAt'] as String),
        releasedByName: json['releasedByName'] == null ? null : json['releasedByName'] as String,
        scopeId: json['scopeId'] == null ? null : (json['scopeId'] as num).toInt(),
        scopeLabel: json['scopeLabel'] as String,
        scopeType: json['scopeType'] as String,
        sku: json['sku'] == null ? null : json['sku'] as String,
        status: json['status'] as String,
        units: (json['units'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (dateField != null) 'dateField': dateField,
        if (dateFrom != null) 'dateFrom': dateFrom,
        if (dateTo != null) 'dateTo': dateTo,
        'id': id,
        if (lotCode != null) 'lotCode': lotCode,
        'lots': lots,
        if (note != null) 'note': note,
        'placedAt': placedAt.toUtc().toIso8601String(),
        'placedBy': placedBy,
        if (placedByName != null) 'placedByName': placedByName,
        if (qcRuleId != null) 'qcRuleId': qcRuleId,
        'reason': reason,
        if (recallId != null) 'recallId': recallId,
        if (releaseNote != null) 'releaseNote': releaseNote,
        if (releasedAt != null) 'releasedAt': releasedAt?.toUtc().toIso8601String(),
        if (releasedByName != null) 'releasedByName': releasedByName,
        if (scopeId != null) 'scopeId': scopeId,
        'scopeLabel': scopeLabel,
        'scopeType': scopeType,
        if (sku != null) 'sku': sku,
        'status': status,
        'units': units,
        'warehouseId': warehouseId,
      };
}

class HoldDto {
  /// For SKU_DATE_RANGE: BEST_BY or RECEIVED
  final String? dateField;
  /// For SKU_DATE_RANGE: YYYY-MM-DD, both included
  final String? dateFrom;
  final String? dateTo;
  /// For SKU_LOT_CODE: the lot code (a lot's scan code), e.g. a recalled batch
  final String? lotCode;
  final String? note;
  /// QC_PENDING, QC_FAILED, DAMAGE, RECALL, CUSTOMER, INVESTIGATION, TEMPERATURE, RETURN_PENDING,
  /// RTV_PENDING or REFURBISH
  final String reason;
  /// For LOT, PALLET and LOCATION: the lot, pallet or storage location id
  final int? scopeId;
  /// LOT, PALLET, LOCATION, SKU, SKU_LOT_CODE or SKU_DATE_RANGE
  final String scopeType;
  /// For SKU and SKU_LOT_CODE
  final String? sku;
  /// For SKU, SKU_LOT_CODE and SKU_DATE_RANGE: one warehouse, or 0 / absent for every warehouse
  final int? warehouseId;

  const HoldDto({
    this.dateField,
    this.dateFrom,
    this.dateTo,
    this.lotCode,
    this.note,
    required this.reason,
    this.scopeId,
    required this.scopeType,
    this.sku,
    this.warehouseId,
  });

  factory HoldDto.fromJson(Map<String, dynamic> json) => HoldDto(
        dateField: json['dateField'] == null ? null : json['dateField'] as String,
        dateFrom: json['dateFrom'] == null ? null : json['dateFrom'] as String,
        dateTo: json['dateTo'] == null ? null : json['dateTo'] as String,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        note: json['note'] == null ? null : json['note'] as String,
        reason: json['reason'] as String,
        scopeId: json['scopeId'] == null ? null : (json['scopeId'] as num).toInt(),
        scopeType: json['scopeType'] as String,
        sku: json['sku'] == null ? null : json['sku'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (dateField != null) 'dateField': dateField,
        if (dateFrom != null) 'dateFrom': dateFrom,
        if (dateTo != null) 'dateTo': dateTo,
        if (lotCode != null) 'lotCode': lotCode,
        if (note != null) 'note': note,
        'reason': reason,
        if (scopeId != null) 'scopeId': scopeId,
        'scopeType': scopeType,
        if (sku != null) 'sku': sku,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// The result of an order import.
class ImportResult {
  /// Orders created, by number
  final List<ImportedOrder> created;
  /// Order numbers that already exist in the warehouse (sent before), left as they are
  final List<String> skipped;

  const ImportResult({
    required this.created,
    required this.skipped,
  });

  factory ImportResult.fromJson(Map<String, dynamic> json) => ImportResult(
        created: (json['created'] as List<dynamic>).map((e) => ImportedOrder.fromJson(e as Map<String, dynamic>)).toList(),
        skipped: (json['skipped'] as List<dynamic>).map((e) => e as String).toList(),
      );

  Map<String, dynamic> toJson() => {
        'created': created.map((e) => e.toJson()).toList(),
        'skipped': skipped,
      };
}

class ImportedOrder {
  final int id;
  final String orderNumber;

  const ImportedOrder({
    required this.id,
    required this.orderNumber,
  });

  factory ImportedOrder.fromJson(Map<String, dynamic> json) => ImportedOrder(
        id: (json['id'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        'orderNumber': orderNumber,
      };
}

class IndirectActivity {
  /// MEETING, TRAINING, CLEANING, EQUIPMENT, WAITING, BREAK or OTHER
  final String activity;
  final DateTime? endedAt;
  final int id;
  final String? note;
  final DateTime startedAt;
  final int userId;
  final int warehouseId;

  const IndirectActivity({
    required this.activity,
    this.endedAt,
    required this.id,
    this.note,
    required this.startedAt,
    required this.userId,
    required this.warehouseId,
  });

  factory IndirectActivity.fromJson(Map<String, dynamic> json) => IndirectActivity(
        activity: json['activity'] as String,
        endedAt: json['endedAt'] == null ? null : DateTime.parse(json['endedAt'] as String),
        id: (json['id'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        startedAt: DateTime.parse(json['startedAt'] as String),
        userId: (json['userId'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'activity': activity,
        if (endedAt != null) 'endedAt': endedAt?.toUtc().toIso8601String(),
        'id': id,
        if (note != null) 'note': note,
        'startedAt': startedAt.toUtc().toIso8601String(),
        'userId': userId,
        'warehouseId': warehouseId,
      };
}

class IndirectDto {
  final String activity;
  final String? note;
  /// Default: the worker's warehouse
  final int? warehouseId;

  const IndirectDto({
    required this.activity,
    this.note,
    this.warehouseId,
  });

  factory IndirectDto.fromJson(Map<String, dynamic> json) => IndirectDto(
        activity: json['activity'] as String,
        note: json['note'] == null ? null : json['note'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'activity': activity,
        if (note != null) 'note': note,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

class InspectionDto {
  final int lotId;
  final String? note;
  /// For a failed REJECT rule: how many units to remove (default: the whole lot)
  final int? rejectQty;
  /// For a FULL serial-tracked item, when part of the lot is rejected: the units to remove
  final List<String>? rejectSerials;
  /// One per checklist item
  final List<CheckResult> results;

  const InspectionDto({
    required this.lotId,
    this.note,
    this.rejectQty,
    this.rejectSerials,
    required this.results,
  });

  factory InspectionDto.fromJson(Map<String, dynamic> json) => InspectionDto(
        lotId: (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        rejectQty: json['rejectQty'] == null ? null : (json['rejectQty'] as num).toInt(),
        rejectSerials: json['rejectSerials'] == null ? null : (json['rejectSerials'] as List<dynamic>).map((e) => e as String).toList(),
        results: (json['results'] as List<dynamic>).map((e) => CheckResult.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'lotId': lotId,
        if (note != null) 'note': note,
        if (rejectQty != null) 'rejectQty': rejectQty,
        if (rejectSerials != null) 'rejectSerials': rejectSerials,
        'results': results.map((e) => e.toJson()).toList(),
      };
}

class InventoryKpis {
  /// Pallets received but not put away
  final int awaitingPutaway;
  /// In-stock lots past their best-by date
  final int expired;
  final int lots;
  /// Items with an open low-stock exception
  final int lowStockItems;
  /// In-stock lots whose best-by date is within `best_by_date_warning_days`
  final int nearExpiry;
  /// Units received or stored
  final int units;

  const InventoryKpis({
    required this.awaitingPutaway,
    required this.expired,
    required this.lots,
    required this.lowStockItems,
    required this.nearExpiry,
    required this.units,
  });

  factory InventoryKpis.fromJson(Map<String, dynamic> json) => InventoryKpis(
        awaitingPutaway: (json['awaitingPutaway'] as num).toInt(),
        expired: (json['expired'] as num).toInt(),
        lots: (json['lots'] as num).toInt(),
        lowStockItems: (json['lowStockItems'] as num).toInt(),
        nearExpiry: (json['nearExpiry'] as num).toInt(),
        units: (json['units'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'awaitingPutaway': awaitingPutaway,
        'expired': expired,
        'lots': lots,
        'lowStockItems': lowStockItems,
        'nearExpiry': nearExpiry,
        'units': units,
      };
}

/// A ledger row, for the API.
class InventoryTransaction {
  /// For a SKU's ledger: its stock on hand in this warehouse after this row
  final int? balanceAfter;
  final String createdAt;
  final int createdBy;
  final String? createdByName;
  /// `qtyDelta` × `unitCost`
  final double? extendedCost;
  final String? fromStatus;
  final int? fromStorageId;
  final String? fromStorageName;
  final int id;
  final int lotId;
  final String? note;
  /// How much the row is about: the size of the change, or the lot's quantity for a move
  final int qty;
  /// The change in stock on hand (signed)
  final int qtyDelta;
  final String? reasonCode;
  final int? refId;
  /// LOAD, PALLET, PICK, CYCLE_COUNT or EXCEPTION
  final String? refType;
  final String sku;
  final String? toStatus;
  final int? toStorageId;
  final String? toStorageName;
  /// RECEIVE, PUTAWAY, MOVE, PICK, SHIP, COUNT or DISPOSE
  final String txnType;
  /// The cost per base unit the row is valued at (design.md §16.10)
  final double? unitCost;
  final int warehouseId;

  const InventoryTransaction({
    this.balanceAfter,
    required this.createdAt,
    required this.createdBy,
    this.createdByName,
    this.extendedCost,
    this.fromStatus,
    this.fromStorageId,
    this.fromStorageName,
    required this.id,
    required this.lotId,
    this.note,
    required this.qty,
    required this.qtyDelta,
    this.reasonCode,
    this.refId,
    this.refType,
    required this.sku,
    this.toStatus,
    this.toStorageId,
    this.toStorageName,
    required this.txnType,
    this.unitCost,
    required this.warehouseId,
  });

  factory InventoryTransaction.fromJson(Map<String, dynamic> json) => InventoryTransaction(
        balanceAfter: json['balanceAfter'] == null ? null : (json['balanceAfter'] as num).toInt(),
        createdAt: json['createdAt'] as String,
        createdBy: (json['createdBy'] as num).toInt(),
        createdByName: json['createdByName'] == null ? null : json['createdByName'] as String,
        extendedCost: json['extendedCost'] == null ? null : (json['extendedCost'] as num).toDouble(),
        fromStatus: json['fromStatus'] == null ? null : json['fromStatus'] as String,
        fromStorageId: json['fromStorageId'] == null ? null : (json['fromStorageId'] as num).toInt(),
        fromStorageName: json['fromStorageName'] == null ? null : json['fromStorageName'] as String,
        id: (json['id'] as num).toInt(),
        lotId: (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        qty: (json['qty'] as num).toInt(),
        qtyDelta: (json['qtyDelta'] as num).toInt(),
        reasonCode: json['reasonCode'] == null ? null : json['reasonCode'] as String,
        refId: json['refId'] == null ? null : (json['refId'] as num).toInt(),
        refType: json['refType'] == null ? null : json['refType'] as String,
        sku: json['sku'] as String,
        toStatus: json['toStatus'] == null ? null : json['toStatus'] as String,
        toStorageId: json['toStorageId'] == null ? null : (json['toStorageId'] as num).toInt(),
        toStorageName: json['toStorageName'] == null ? null : json['toStorageName'] as String,
        txnType: json['txnType'] as String,
        unitCost: json['unitCost'] == null ? null : (json['unitCost'] as num).toDouble(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (balanceAfter != null) 'balanceAfter': balanceAfter,
        'createdAt': createdAt,
        'createdBy': createdBy,
        if (createdByName != null) 'createdByName': createdByName,
        if (extendedCost != null) 'extendedCost': extendedCost,
        if (fromStatus != null) 'fromStatus': fromStatus,
        if (fromStorageId != null) 'fromStorageId': fromStorageId,
        if (fromStorageName != null) 'fromStorageName': fromStorageName,
        'id': id,
        'lotId': lotId,
        if (note != null) 'note': note,
        'qty': qty,
        'qtyDelta': qtyDelta,
        if (reasonCode != null) 'reasonCode': reasonCode,
        if (refId != null) 'refId': refId,
        if (refType != null) 'refType': refType,
        'sku': sku,
        if (toStatus != null) 'toStatus': toStatus,
        if (toStorageId != null) 'toStorageId': toStorageId,
        if (toStorageName != null) 'toStorageName': toStorageName,
        'txnType': txnType,
        if (unitCost != null) 'unitCost': unitCost,
        'warehouseId': warehouseId,
      };
}

class Invitation {
  /// Whether the link was emailed (needs SMTP_URL)
  final bool emailed;
  final DateTime expiresAt;
  /// The page to set a password: `/invite/<token>`. Shown once; only its hash is kept.
  final String invitePath;
  final String message;
  final int userId;
  final String username;

  const Invitation({
    required this.emailed,
    required this.expiresAt,
    required this.invitePath,
    required this.message,
    required this.userId,
    required this.username,
  });

  factory Invitation.fromJson(Map<String, dynamic> json) => Invitation(
        emailed: json['emailed'] as bool,
        expiresAt: DateTime.parse(json['expiresAt'] as String),
        invitePath: json['invitePath'] as String,
        message: json['message'] as String,
        userId: (json['userId'] as num).toInt(),
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        'emailed': emailed,
        'expiresAt': expiresAt.toUtc().toIso8601String(),
        'invitePath': invitePath,
        'message': message,
        'userId': userId,
        'username': username,
      };
}

class InviteDto {
  final String emailAddress;
  final String firstName;
  final String lastName;

  const InviteDto({
    required this.emailAddress,
    required this.firstName,
    required this.lastName,
  });

  factory InviteDto.fromJson(Map<String, dynamic> json) => InviteDto(
        emailAddress: json['emailAddress'] as String,
        firstName: json['firstName'] as String,
        lastName: json['lastName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'emailAddress': emailAddress,
        'firstName': firstName,
        'lastName': lastName,
      };
}

class Item {
  final String? defaultUom;
  final double? defaultUomDepth;
  final double? defaultUomHeight;
  final double? defaultUomWeight;
  final double? defaultUomWidth;
  final int? id;
  final String? imageId;
  final String name;
  final int? preferedVendorId;
  final int? preferedWarehouseId;
  final int? safetyStockQty;
  final int? safteyStockReorderQty;
  final String sku;
  final double? tempertureMax;
  final double? tempertureMin;
  /// What one unit is worth, for the valuation report
  final double? unitCost;

  const Item({
    this.defaultUom,
    this.defaultUomDepth,
    this.defaultUomHeight,
    this.defaultUomWeight,
    this.defaultUomWidth,
    this.id,
    this.imageId,
    required this.name,
    this.preferedVendorId,
    this.preferedWarehouseId,
    this.safetyStockQty,
    this.safteyStockReorderQty,
    required this.sku,
    this.tempertureMax,
    this.tempertureMin,
    this.unitCost,
  });

  factory Item.fromJson(Map<String, dynamic> json) => Item(
        defaultUom: json['defaultUom'] == null ? null : json['defaultUom'] as String,
        defaultUomDepth: json['defaultUomDepth'] == null ? null : (json['defaultUomDepth'] as num).toDouble(),
        defaultUomHeight: json['defaultUomHeight'] == null ? null : (json['defaultUomHeight'] as num).toDouble(),
        defaultUomWeight: json['defaultUomWeight'] == null ? null : (json['defaultUomWeight'] as num).toDouble(),
        defaultUomWidth: json['defaultUomWidth'] == null ? null : (json['defaultUomWidth'] as num).toDouble(),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        imageId: json['imageId'] == null ? null : json['imageId'] as String,
        name: json['name'] as String,
        preferedVendorId: json['preferedVendorId'] == null ? null : (json['preferedVendorId'] as num).toInt(),
        preferedWarehouseId: json['preferedWarehouseId'] == null ? null : (json['preferedWarehouseId'] as num).toInt(),
        safetyStockQty: json['safetyStockQty'] == null ? null : (json['safetyStockQty'] as num).toInt(),
        safteyStockReorderQty: json['safteyStockReorderQty'] == null ? null : (json['safteyStockReorderQty'] as num).toInt(),
        sku: json['sku'] as String,
        tempertureMax: json['tempertureMax'] == null ? null : (json['tempertureMax'] as num).toDouble(),
        tempertureMin: json['tempertureMin'] == null ? null : (json['tempertureMin'] as num).toDouble(),
        unitCost: json['unitCost'] == null ? null : (json['unitCost'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (defaultUom != null) 'defaultUom': defaultUom,
        if (defaultUomDepth != null) 'defaultUomDepth': defaultUomDepth,
        if (defaultUomHeight != null) 'defaultUomHeight': defaultUomHeight,
        if (defaultUomWeight != null) 'defaultUomWeight': defaultUomWeight,
        if (defaultUomWidth != null) 'defaultUomWidth': defaultUomWidth,
        if (id != null) 'id': id,
        if (imageId != null) 'imageId': imageId,
        'name': name,
        if (preferedVendorId != null) 'preferedVendorId': preferedVendorId,
        if (preferedWarehouseId != null) 'preferedWarehouseId': preferedWarehouseId,
        if (safetyStockQty != null) 'safetyStockQty': safetyStockQty,
        if (safteyStockReorderQty != null) 'safteyStockReorderQty': safteyStockReorderQty,
        'sku': sku,
        if (tempertureMax != null) 'tempertureMax': tempertureMax,
        if (tempertureMin != null) 'tempertureMin': tempertureMin,
        if (unitCost != null) 'unitCost': unitCost,
      };
}

class ItemDto {
  final String? defaultUom;
  final double? defaultUomDepth;
  final double? defaultUomHeight;
  final double? defaultUomWeight;
  final double? defaultUomWidth;
  final int? id;
  final String? imageId;
  final String name;
  final int? preferedVendorId;
  final int? preferedWarehouseId;
  final int? safetyStockQty;
  final int? safteyStockReorderQty;
  final String sku;
  final double? tempertureMax;
  final double? tempertureMin;
  /// What one unit is worth, for the valuation report
  final double? unitCost;
  /// Units to add or update (`PATCH /items`); units not sent are kept. A new item without
  /// units gets a base unit from `defaultUom`.
  final List<ItemUomDto>? uoms;

  const ItemDto({
    this.defaultUom,
    this.defaultUomDepth,
    this.defaultUomHeight,
    this.defaultUomWeight,
    this.defaultUomWidth,
    this.id,
    this.imageId,
    required this.name,
    this.preferedVendorId,
    this.preferedWarehouseId,
    this.safetyStockQty,
    this.safteyStockReorderQty,
    required this.sku,
    this.tempertureMax,
    this.tempertureMin,
    this.unitCost,
    this.uoms,
  });

  factory ItemDto.fromJson(Map<String, dynamic> json) => ItemDto(
        defaultUom: json['defaultUom'] == null ? null : json['defaultUom'] as String,
        defaultUomDepth: json['defaultUomDepth'] == null ? null : (json['defaultUomDepth'] as num).toDouble(),
        defaultUomHeight: json['defaultUomHeight'] == null ? null : (json['defaultUomHeight'] as num).toDouble(),
        defaultUomWeight: json['defaultUomWeight'] == null ? null : (json['defaultUomWeight'] as num).toDouble(),
        defaultUomWidth: json['defaultUomWidth'] == null ? null : (json['defaultUomWidth'] as num).toDouble(),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        imageId: json['imageId'] == null ? null : json['imageId'] as String,
        name: json['name'] as String,
        preferedVendorId: json['preferedVendorId'] == null ? null : (json['preferedVendorId'] as num).toInt(),
        preferedWarehouseId: json['preferedWarehouseId'] == null ? null : (json['preferedWarehouseId'] as num).toInt(),
        safetyStockQty: json['safetyStockQty'] == null ? null : (json['safetyStockQty'] as num).toInt(),
        safteyStockReorderQty: json['safteyStockReorderQty'] == null ? null : (json['safteyStockReorderQty'] as num).toInt(),
        sku: json['sku'] as String,
        tempertureMax: json['tempertureMax'] == null ? null : (json['tempertureMax'] as num).toDouble(),
        tempertureMin: json['tempertureMin'] == null ? null : (json['tempertureMin'] as num).toDouble(),
        unitCost: json['unitCost'] == null ? null : (json['unitCost'] as num).toDouble(),
        uoms: json['uoms'] == null ? null : (json['uoms'] as List<dynamic>).map((e) => ItemUomDto.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        if (defaultUom != null) 'defaultUom': defaultUom,
        if (defaultUomDepth != null) 'defaultUomDepth': defaultUomDepth,
        if (defaultUomHeight != null) 'defaultUomHeight': defaultUomHeight,
        if (defaultUomWeight != null) 'defaultUomWeight': defaultUomWeight,
        if (defaultUomWidth != null) 'defaultUomWidth': defaultUomWidth,
        if (id != null) 'id': id,
        if (imageId != null) 'imageId': imageId,
        'name': name,
        if (preferedVendorId != null) 'preferedVendorId': preferedVendorId,
        if (preferedWarehouseId != null) 'preferedWarehouseId': preferedWarehouseId,
        if (safetyStockQty != null) 'safetyStockQty': safetyStockQty,
        if (safteyStockReorderQty != null) 'safteyStockReorderQty': safteyStockReorderQty,
        'sku': sku,
        if (tempertureMax != null) 'tempertureMax': tempertureMax,
        if (tempertureMin != null) 'tempertureMin': tempertureMin,
        if (unitCost != null) 'unitCost': unitCost,
        if (uoms != null) 'uoms': uoms?.map((e) => e.toJson()).toList(),
      };
}

/// How an item is described to a carrier.
class ItemFreight {
  /// NMFC class, 50 to 500
  final String? freightClass;
  final bool? hazmat;
  /// The shipping description of a hazardous item, e.g. "UN1993, Flammable liquid, n.o.s., 3, PG III"
  final String? hazmatDescription;
  /// NMFC item number, e.g. 79300-07
  final String? nmfcCode;
  final String? sku;

  const ItemFreight({
    this.freightClass,
    this.hazmat,
    this.hazmatDescription,
    this.nmfcCode,
    this.sku,
  });

  factory ItemFreight.fromJson(Map<String, dynamic> json) => ItemFreight(
        freightClass: json['freightClass'] == null ? null : json['freightClass'] as String,
        hazmat: json['hazmat'] == null ? null : json['hazmat'] as bool,
        hazmatDescription: json['hazmatDescription'] == null ? null : json['hazmatDescription'] as String,
        nmfcCode: json['nmfcCode'] == null ? null : json['nmfcCode'] as String,
        sku: json['sku'] == null ? null : json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (freightClass != null) 'freightClass': freightClass,
        if (hazmat != null) 'hazmat': hazmat,
        if (hazmatDescription != null) 'hazmatDescription': hazmatDescription,
        if (nmfcCode != null) 'nmfcCode': nmfcCode,
        if (sku != null) 'sku': sku,
      };
}

/// An item's units of measure, largest first (design.md §16.2).
/// An item found by search: for pickers (the web app's item picker, design.md §9).
class ItemMatch {
  final String? defaultUom;
  final String name;
  /// Units in stock (not shipped, expired or removed), in all warehouses or the one asked for
  final int onHand;
  final String sku;

  const ItemMatch({
    this.defaultUom,
    required this.name,
    required this.onHand,
    required this.sku,
  });

  factory ItemMatch.fromJson(Map<String, dynamic> json) => ItemMatch(
        defaultUom: json['defaultUom'] == null ? null : json['defaultUom'] as String,
        name: json['name'] as String,
        onHand: (json['onHand'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (defaultUom != null) 'defaultUom': defaultUom,
        'name': name,
        'onHand': onHand,
        'sku': sku,
      };
}

class ItemSummary {
  /// The item's ABC class in the warehouse (design.md §20.1); null for all warehouses or before a run
  final String? abcClass;
  /// The soonest best-by date of the item's lots; none when no lot has one (non-perishables).
  final DateTime? bestByDate;
  final String? defaultUom;
  final double? defaultUomDepth;
  final double? defaultUomHeight;
  final double? defaultUomWeight;
  final double? defaultUomWidth;
  /// Units on hold (design.md §16.4)
  final int? heldQty;
  final int id;
  final String? imageId;
  final int itemQty;
  final String name;
  final int numOfLots;
  final int? preferedVendorId;
  final int? preferedWarehouseId;
  /// The quantity in the item's units, e.g. "3 CS + 4 EA"
  final String? qtyDisplay;
  final int? safetyStockQty;
  final int? safteyStockReorderQty;
  final String sku;
  final double? tempertureMax;
  final double? tempertureMin;
  /// What one unit is worth, for the valuation report
  final double? unitCost;

  const ItemSummary({
    this.abcClass,
    this.bestByDate,
    this.defaultUom,
    this.defaultUomDepth,
    this.defaultUomHeight,
    this.defaultUomWeight,
    this.defaultUomWidth,
    this.heldQty,
    required this.id,
    this.imageId,
    required this.itemQty,
    required this.name,
    required this.numOfLots,
    this.preferedVendorId,
    this.preferedWarehouseId,
    this.qtyDisplay,
    this.safetyStockQty,
    this.safteyStockReorderQty,
    required this.sku,
    this.tempertureMax,
    this.tempertureMin,
    this.unitCost,
  });

  factory ItemSummary.fromJson(Map<String, dynamic> json) => ItemSummary(
        abcClass: json['abcClass'] == null ? null : json['abcClass'] as String,
        bestByDate: json['bestByDate'] == null ? null : DateTime.parse(json['bestByDate'] as String),
        defaultUom: json['defaultUom'] == null ? null : json['defaultUom'] as String,
        defaultUomDepth: json['defaultUomDepth'] == null ? null : (json['defaultUomDepth'] as num).toDouble(),
        defaultUomHeight: json['defaultUomHeight'] == null ? null : (json['defaultUomHeight'] as num).toDouble(),
        defaultUomWeight: json['defaultUomWeight'] == null ? null : (json['defaultUomWeight'] as num).toDouble(),
        defaultUomWidth: json['defaultUomWidth'] == null ? null : (json['defaultUomWidth'] as num).toDouble(),
        heldQty: json['heldQty'] == null ? null : (json['heldQty'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        imageId: json['imageId'] == null ? null : json['imageId'] as String,
        itemQty: (json['itemQty'] as num).toInt(),
        name: json['name'] as String,
        numOfLots: (json['numOfLots'] as num).toInt(),
        preferedVendorId: json['preferedVendorId'] == null ? null : (json['preferedVendorId'] as num).toInt(),
        preferedWarehouseId: json['preferedWarehouseId'] == null ? null : (json['preferedWarehouseId'] as num).toInt(),
        qtyDisplay: json['qtyDisplay'] == null ? null : json['qtyDisplay'] as String,
        safetyStockQty: json['safetyStockQty'] == null ? null : (json['safetyStockQty'] as num).toInt(),
        safteyStockReorderQty: json['safteyStockReorderQty'] == null ? null : (json['safteyStockReorderQty'] as num).toInt(),
        sku: json['sku'] as String,
        tempertureMax: json['tempertureMax'] == null ? null : (json['tempertureMax'] as num).toDouble(),
        tempertureMin: json['tempertureMin'] == null ? null : (json['tempertureMin'] as num).toDouble(),
        unitCost: json['unitCost'] == null ? null : (json['unitCost'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (abcClass != null) 'abcClass': abcClass,
        if (bestByDate != null) 'bestByDate': bestByDate?.toUtc().toIso8601String(),
        if (defaultUom != null) 'defaultUom': defaultUom,
        if (defaultUomDepth != null) 'defaultUomDepth': defaultUomDepth,
        if (defaultUomHeight != null) 'defaultUomHeight': defaultUomHeight,
        if (defaultUomWeight != null) 'defaultUomWeight': defaultUomWeight,
        if (defaultUomWidth != null) 'defaultUomWidth': defaultUomWidth,
        if (heldQty != null) 'heldQty': heldQty,
        'id': id,
        if (imageId != null) 'imageId': imageId,
        'itemQty': itemQty,
        'name': name,
        'numOfLots': numOfLots,
        if (preferedVendorId != null) 'preferedVendorId': preferedVendorId,
        if (preferedWarehouseId != null) 'preferedWarehouseId': preferedWarehouseId,
        if (qtyDisplay != null) 'qtyDisplay': qtyDisplay,
        if (safetyStockQty != null) 'safetyStockQty': safetyStockQty,
        if (safteyStockReorderQty != null) 'safteyStockReorderQty': safteyStockReorderQty,
        'sku': sku,
        if (tempertureMax != null) 'tempertureMax': tempertureMax,
        if (tempertureMin != null) 'tempertureMin': tempertureMin,
        if (unitCost != null) 'unitCost': unitCost,
      };
}

/// One of an item's units.
class ItemUom {
  final double? depth;
  final String? gtin;
  final double? height;
  final int id;
  final bool isBase;
  final bool isPickingDefault;
  final bool isReceivingDefault;
  final String? name;
  /// How many base units one of these holds (1 for the base unit)
  final int qtyInBase;
  final String sku;
  /// Short code, e.g. EA, CS, PL
  final String uomCode;
  /// Weight and size of one of these; the base unit uses the item's own
  final double? weight;
  final double? width;

  const ItemUom({
    this.depth,
    this.gtin,
    this.height,
    required this.id,
    required this.isBase,
    required this.isPickingDefault,
    required this.isReceivingDefault,
    this.name,
    required this.qtyInBase,
    required this.sku,
    required this.uomCode,
    this.weight,
    this.width,
  });

  factory ItemUom.fromJson(Map<String, dynamic> json) => ItemUom(
        depth: json['depth'] == null ? null : (json['depth'] as num).toDouble(),
        gtin: json['gtin'] == null ? null : json['gtin'] as String,
        height: json['height'] == null ? null : (json['height'] as num).toDouble(),
        id: (json['id'] as num).toInt(),
        isBase: json['isBase'] as bool,
        isPickingDefault: json['isPickingDefault'] as bool,
        isReceivingDefault: json['isReceivingDefault'] as bool,
        name: json['name'] == null ? null : json['name'] as String,
        qtyInBase: (json['qtyInBase'] as num).toInt(),
        sku: json['sku'] as String,
        uomCode: json['uomCode'] as String,
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
        width: json['width'] == null ? null : (json['width'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (depth != null) 'depth': depth,
        if (gtin != null) 'gtin': gtin,
        if (height != null) 'height': height,
        'id': id,
        'isBase': isBase,
        'isPickingDefault': isPickingDefault,
        'isReceivingDefault': isReceivingDefault,
        if (name != null) 'name': name,
        'qtyInBase': qtyInBase,
        'sku': sku,
        'uomCode': uomCode,
        if (weight != null) 'weight': weight,
        if (width != null) 'width': width,
      };
}

/// A unit to save (`PUT /items/{sku}/uoms`, or `uoms` in `PATCH /items`).
class ItemUomDto {
  final double? depth;
  /// GTIN-8, -12, -13 or -14 with a valid check digit
  final String? gtin;
  final double? height;
  final bool? isBase;
  final bool? isPickingDefault;
  final bool? isReceivingDefault;
  final String? name;
  /// How many base units one of these holds: 1 for the base unit, more for the others
  final int qtyInBase;
  /// 1–16 letters, digits, `-` or `_`; stored in upper case
  final String uomCode;
  final double? weight;
  final double? width;

  const ItemUomDto({
    this.depth,
    this.gtin,
    this.height,
    this.isBase,
    this.isPickingDefault,
    this.isReceivingDefault,
    this.name,
    required this.qtyInBase,
    required this.uomCode,
    this.weight,
    this.width,
  });

  factory ItemUomDto.fromJson(Map<String, dynamic> json) => ItemUomDto(
        depth: json['depth'] == null ? null : (json['depth'] as num).toDouble(),
        gtin: json['gtin'] == null ? null : json['gtin'] as String,
        height: json['height'] == null ? null : (json['height'] as num).toDouble(),
        isBase: json['isBase'] == null ? null : json['isBase'] as bool,
        isPickingDefault: json['isPickingDefault'] == null ? null : json['isPickingDefault'] as bool,
        isReceivingDefault: json['isReceivingDefault'] == null ? null : json['isReceivingDefault'] as bool,
        name: json['name'] == null ? null : json['name'] as String,
        qtyInBase: (json['qtyInBase'] as num).toInt(),
        uomCode: json['uomCode'] as String,
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
        width: json['width'] == null ? null : (json['width'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (depth != null) 'depth': depth,
        if (gtin != null) 'gtin': gtin,
        if (height != null) 'height': height,
        if (isBase != null) 'isBase': isBase,
        if (isPickingDefault != null) 'isPickingDefault': isPickingDefault,
        if (isReceivingDefault != null) 'isReceivingDefault': isReceivingDefault,
        if (name != null) 'name': name,
        'qtyInBase': qtyInBase,
        'uomCode': uomCode,
        if (weight != null) 'weight': weight,
        if (width != null) 'width': width,
      };
}

/// One kind of work in a shift.
class KindPlan {
  /// Scheduled workers who may do this kind
  final int ableWorkers;
  /// What the same shift usually needs (the last four same weekdays)
  final double baselineHours;
  final String kind;
  final int lines;
  /// The known work's hours at the expected utilization
  final double requiredHours;
  /// Known work: tasks, units and lines
  final int tasks;
  final int units;

  const KindPlan({
    required this.ableWorkers,
    required this.baselineHours,
    required this.kind,
    required this.lines,
    required this.requiredHours,
    required this.tasks,
    required this.units,
  });

  factory KindPlan.fromJson(Map<String, dynamic> json) => KindPlan(
        ableWorkers: (json['ableWorkers'] as num).toInt(),
        baselineHours: (json['baselineHours'] as num).toDouble(),
        kind: json['kind'] as String,
        lines: (json['lines'] as num).toInt(),
        requiredHours: (json['requiredHours'] as num).toDouble(),
        tasks: (json['tasks'] as num).toInt(),
        units: (json['units'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'ableWorkers': ableWorkers,
        'baselineHours': baselineHours,
        'kind': kind,
        'lines': lines,
        'requiredHours': requiredHours,
        'tasks': tasks,
        'units': units,
      };
}

class KitStatusDto {
  /// DONE: the assembly location scanned, checked when given
  final String? assemblyScanCode;
  /// PICKING (release), DONE (complete) or CANCELLED
  final String status;

  const KitStatusDto({
    this.assemblyScanCode,
    required this.status,
  });

  factory KitStatusDto.fromJson(Map<String, dynamic> json) => KitStatusDto(
        assemblyScanCode: json['assemblyScanCode'] == null ? null : json['assemblyScanCode'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (assemblyScanCode != null) 'assemblyScanCode': assemblyScanCode,
        'status': status,
      };
}

class KitWorkOrder {
  final String assemblyName;
  final String assemblyScanCode;
  final int assemblyStorageId;
  final int bomId;
  final DateTime? createdAt;
  /// BUILD or BREAK
  final String direction;
  final DateTime? dueAt;
  final DateTime? finishedAt;
  final int id;
  final String kitSku;
  final List<WorkOrderLine> lines;
  final String? note;
  final int qty;
  final int? resultLotId;
  final int? sourceLotId;
  /// PLANNED, PICKING, BUILDING, DONE or CANCELLED
  final String status;
  final int tasksDone;
  /// Its MOVE tasks not yet done
  final int tasksOpen;
  final int warehouseId;

  const KitWorkOrder({
    required this.assemblyName,
    required this.assemblyScanCode,
    required this.assemblyStorageId,
    required this.bomId,
    this.createdAt,
    required this.direction,
    this.dueAt,
    this.finishedAt,
    required this.id,
    required this.kitSku,
    required this.lines,
    this.note,
    required this.qty,
    this.resultLotId,
    this.sourceLotId,
    required this.status,
    required this.tasksDone,
    required this.tasksOpen,
    required this.warehouseId,
  });

  factory KitWorkOrder.fromJson(Map<String, dynamic> json) => KitWorkOrder(
        assemblyName: json['assemblyName'] as String,
        assemblyScanCode: json['assemblyScanCode'] as String,
        assemblyStorageId: (json['assemblyStorageId'] as num).toInt(),
        bomId: (json['bomId'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        direction: json['direction'] as String,
        dueAt: json['dueAt'] == null ? null : DateTime.parse(json['dueAt'] as String),
        finishedAt: json['finishedAt'] == null ? null : DateTime.parse(json['finishedAt'] as String),
        id: (json['id'] as num).toInt(),
        kitSku: json['kitSku'] as String,
        lines: (json['lines'] as List<dynamic>).map((e) => WorkOrderLine.fromJson(e as Map<String, dynamic>)).toList(),
        note: json['note'] == null ? null : json['note'] as String,
        qty: (json['qty'] as num).toInt(),
        resultLotId: json['resultLotId'] == null ? null : (json['resultLotId'] as num).toInt(),
        sourceLotId: json['sourceLotId'] == null ? null : (json['sourceLotId'] as num).toInt(),
        status: json['status'] as String,
        tasksDone: (json['tasksDone'] as num).toInt(),
        tasksOpen: (json['tasksOpen'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'assemblyName': assemblyName,
        'assemblyScanCode': assemblyScanCode,
        'assemblyStorageId': assemblyStorageId,
        'bomId': bomId,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        'direction': direction,
        if (dueAt != null) 'dueAt': dueAt?.toUtc().toIso8601String(),
        if (finishedAt != null) 'finishedAt': finishedAt?.toUtc().toIso8601String(),
        'id': id,
        'kitSku': kitSku,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (note != null) 'note': note,
        'qty': qty,
        if (resultLotId != null) 'resultLotId': resultLotId,
        if (sourceLotId != null) 'sourceLotId': sourceLotId,
        'status': status,
        'tasksDone': tasksDone,
        'tasksOpen': tasksOpen,
        'warehouseId': warehouseId,
      };
}

class KitWorkOrderDto {
  final int assemblyStorageId;
  /// BUILD (default) or BREAK
  final String? direction;
  final DateTime? dueAt;
  final String kitSku;
  /// BREAK: the kit lot to break
  final int? lotId;
  final String? note;
  final int qty;
  final int warehouseId;

  const KitWorkOrderDto({
    required this.assemblyStorageId,
    this.direction,
    this.dueAt,
    required this.kitSku,
    this.lotId,
    this.note,
    required this.qty,
    required this.warehouseId,
  });

  factory KitWorkOrderDto.fromJson(Map<String, dynamic> json) => KitWorkOrderDto(
        assemblyStorageId: (json['assemblyStorageId'] as num).toInt(),
        direction: json['direction'] == null ? null : json['direction'] as String,
        dueAt: json['dueAt'] == null ? null : DateTime.parse(json['dueAt'] as String),
        kitSku: json['kitSku'] as String,
        lotId: json['lotId'] == null ? null : (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        qty: (json['qty'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'assemblyStorageId': assemblyStorageId,
        if (direction != null) 'direction': direction,
        if (dueAt != null) 'dueAt': dueAt?.toUtc().toIso8601String(),
        'kitSku': kitSku,
        if (lotId != null) 'lotId': lotId,
        if (note != null) 'note': note,
        'qty': qty,
        'warehouseId': warehouseId,
      };
}

/// A KPI's definition, as the app shows it next to the number.
class KpiDefinition {
  /// ratio or median
  final String aggregate;
  final String formula;
  final bool higherIsBetter;
  final String id;
  final String name;
  /// What the drill-down lists
  final String records;
  final String source;
  /// percent, hours or per_hour
  final String unit;

  const KpiDefinition({
    required this.aggregate,
    required this.formula,
    required this.higherIsBetter,
    required this.id,
    required this.name,
    required this.records,
    required this.source,
    required this.unit,
  });

  factory KpiDefinition.fromJson(Map<String, dynamic> json) => KpiDefinition(
        aggregate: json['aggregate'] as String,
        formula: json['formula'] as String,
        higherIsBetter: json['higherIsBetter'] as bool,
        id: json['id'] as String,
        name: json['name'] as String,
        records: json['records'] as String,
        source: json['source'] as String,
        unit: json['unit'] as String,
      );

  Map<String, dynamic> toJson() => {
        'aggregate': aggregate,
        'formula': formula,
        'higherIsBetter': higherIsBetter,
        'id': id,
        'name': name,
        'records': records,
        'source': source,
        'unit': unit,
      };
}

/// The records behind one day's value.
class KpiDrill {
  final String day;
  final KpiDefinition kpi;
  final KpiPoint point;
  final List<KpiRecord> records;

  const KpiDrill({
    required this.day,
    required this.kpi,
    required this.point,
    required this.records,
  });

  factory KpiDrill.fromJson(Map<String, dynamic> json) => KpiDrill(
        day: json['day'] as String,
        kpi: KpiDefinition.fromJson(json['kpi'] as Map<String, dynamic>),
        point: KpiPoint.fromJson(json['point'] as Map<String, dynamic>),
        records: (json['records'] as List<dynamic>).map((e) => KpiRecord.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'day': day,
        'kpi': kpi.toJson(),
        'point': point.toJson(),
        'records': records.map((e) => e.toJson()).toList(),
      };
}

/// A KPI's value for one bucket (a day, a week from its Monday, or a month from its first day).
class KpiPoint {
  /// The bucket's first day, in the warehouse's time zone
  final String bucket;
  /// Records behind it
  final int count;
  final double denominator;
  final double numerator;
  /// None when the bucket has no records (no value, not zero)
  final double? value;

  const KpiPoint({
    required this.bucket,
    required this.count,
    required this.denominator,
    required this.numerator,
    this.value,
  });

  factory KpiPoint.fromJson(Map<String, dynamic> json) => KpiPoint(
        bucket: json['bucket'] as String,
        count: (json['count'] as num).toInt(),
        denominator: (json['denominator'] as num).toDouble(),
        numerator: (json['numerator'] as num).toDouble(),
        value: json['value'] == null ? null : (json['value'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'bucket': bucket,
        'count': count,
        'denominator': denominator,
        'numerator': numerator,
        if (value != null) 'value': value,
      };
}

/// A record behind a KPI value (the drill-down).
class KpiRecord {
  /// When it counts (UTC), or the local day for snapshots
  final String at;
  final double denominator;
  /// On-time shipment: the requested ship date
  final String? due;
  final String? label;
  final double numerator;
  final int refId;
  /// ORDER, ORDER_LINE, PALLET, LOAD, WORK_TASK, CYCLE_COUNT, APPOINTMENT or WAREHOUSE
  final String refType;

  const KpiRecord({
    required this.at,
    required this.denominator,
    this.due,
    this.label,
    required this.numerator,
    required this.refId,
    required this.refType,
  });

  factory KpiRecord.fromJson(Map<String, dynamic> json) => KpiRecord(
        at: json['at'] as String,
        denominator: (json['denominator'] as num).toDouble(),
        due: json['due'] == null ? null : json['due'] as String,
        label: json['label'] == null ? null : json['label'] as String,
        numerator: (json['numerator'] as num).toDouble(),
        refId: (json['refId'] as num).toInt(),
        refType: json['refType'] as String,
      );

  Map<String, dynamic> toJson() => {
        'at': at,
        'denominator': denominator,
        if (due != null) 'due': due,
        if (label != null) 'label': label,
        'numerator': numerator,
        'refId': refId,
        'refType': refType,
      };
}

/// Every KPI for a warehouse and range (`GET /kpis`).
class KpiReport {
  final String from;
  /// day, week or month
  final String grain;
  final List<KpiSeries> kpis;
  final String timeZone;
  final String to;
  final int warehouseId;

  const KpiReport({
    required this.from,
    required this.grain,
    required this.kpis,
    required this.timeZone,
    required this.to,
    required this.warehouseId,
  });

  factory KpiReport.fromJson(Map<String, dynamic> json) => KpiReport(
        from: json['from'] as String,
        grain: json['grain'] as String,
        kpis: (json['kpis'] as List<dynamic>).map((e) => KpiSeries.fromJson(e as Map<String, dynamic>)).toList(),
        timeZone: json['timeZone'] as String,
        to: json['to'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'from': from,
        'grain': grain,
        'kpis': kpis.map((e) => e.toJson()).toList(),
        'timeZone': timeZone,
        'to': to,
        'warehouseId': warehouseId,
      };
}

/// One KPI over a range.
class KpiSeries {
  final bool higherIsBetter;
  final String kpi;
  final String name;
  final List<KpiPoint> points;
  /// good, warning or bad: the total against the target and warning level (None without a target)
  final String? status;
  final double? target;
  /// The whole range, from its records
  final KpiPoint total;
  final String unit;
  final double? warning;

  const KpiSeries({
    required this.higherIsBetter,
    required this.kpi,
    required this.name,
    required this.points,
    this.status,
    this.target,
    required this.total,
    required this.unit,
    this.warning,
  });

  factory KpiSeries.fromJson(Map<String, dynamic> json) => KpiSeries(
        higherIsBetter: json['higherIsBetter'] as bool,
        kpi: json['kpi'] as String,
        name: json['name'] as String,
        points: (json['points'] as List<dynamic>).map((e) => KpiPoint.fromJson(e as Map<String, dynamic>)).toList(),
        status: json['status'] == null ? null : json['status'] as String,
        target: json['target'] == null ? null : (json['target'] as num).toDouble(),
        total: KpiPoint.fromJson(json['total'] as Map<String, dynamic>),
        unit: json['unit'] as String,
        warning: json['warning'] == null ? null : (json['warning'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'higherIsBetter': higherIsBetter,
        'kpi': kpi,
        'name': name,
        'points': points.map((e) => e.toJson()).toList(),
        if (status != null) 'status': status,
        if (target != null) 'target': target,
        'total': total.toJson(),
        'unit': unit,
        if (warning != null) 'warning': warning,
      };
}

/// A KPI's target and warning level for a warehouse.
class KpiTarget {
  final bool higherIsBetter;
  final String kpi;
  final String name;
  /// The warehouse it is set for (0 = the default for every warehouse)
  final int? setFor;
  final double? target;
  final String unit;
  final double? warning;

  const KpiTarget({
    required this.higherIsBetter,
    required this.kpi,
    required this.name,
    this.setFor,
    this.target,
    required this.unit,
    this.warning,
  });

  factory KpiTarget.fromJson(Map<String, dynamic> json) => KpiTarget(
        higherIsBetter: json['higherIsBetter'] as bool,
        kpi: json['kpi'] as String,
        name: json['name'] as String,
        setFor: json['setFor'] == null ? null : (json['setFor'] as num).toInt(),
        target: json['target'] == null ? null : (json['target'] as num).toDouble(),
        unit: json['unit'] as String,
        warning: json['warning'] == null ? null : (json['warning'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'higherIsBetter': higherIsBetter,
        'kpi': kpi,
        'name': name,
        if (setFor != null) 'setFor': setFor,
        if (target != null) 'target': target,
        'unit': unit,
        if (warning != null) 'warning': warning,
      };
}

class KpiTargetDto {
  final String kpi;
  /// Both empty removes the warehouse's target
  final double? target;
  /// 0 = the default for every warehouse
  final int? warehouseId;
  final double? warning;

  const KpiTargetDto({
    required this.kpi,
    this.target,
    this.warehouseId,
    this.warning,
  });

  factory KpiTargetDto.fromJson(Map<String, dynamic> json) => KpiTargetDto(
        kpi: json['kpi'] as String,
        target: json['target'] == null ? null : (json['target'] as num).toDouble(),
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
        warning: json['warning'] == null ? null : (json['warning'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'kpi': kpi,
        if (target != null) 'target': target,
        if (warehouseId != null) 'warehouseId': warehouseId,
        if (warning != null) 'warning': warning,
      };
}

/// One bar code on the label.
class LabelBarcode {
  /// What the bar code holds. A GS1-128 bar code starts with FNC1 (implied) and has an ASCII
  /// group separator (0x1D) as FNC1 after each variable-length element but the last
  final String data;
  /// GS1-128 (true) or plain Code 128
  final bool gs1;
  /// The line printed under it, e.g. "(00) 112345670000000017"
  final String text;

  const LabelBarcode({
    required this.data,
    required this.gs1,
    required this.text,
  });

  factory LabelBarcode.fromJson(Map<String, dynamic> json) => LabelBarcode(
        data: json['data'] as String,
        gs1: json['gs1'] as bool,
        text: json['text'] as String,
      );

  Map<String, dynamic> toJson() => {
        'data': data,
        'gs1': gs1,
        'text': text,
      };
}

class LabelDto {
  /// Give the pallet a new LPN even though it has a code (one that won't scan). Without it a
  /// pallet with a code gets its label reprinted.
  final bool? replace;

  const LabelDto({
    this.replace,
  });

  factory LabelDto.fromJson(Map<String, dynamic> json) => LabelDto(
        replace: json['replace'] == null ? null : json['replace'] as bool,
      );

  Map<String, dynamic> toJson() => {
        if (replace != null) 'replace': replace,
      };
}

/// What is on a labelled pallet, by item and lot.
class LabelLine {
  final DateTime? bestBy;
  final String? itemName;
  final String? lotCode;
  /// Base units
  final int qty;
  final String sku;

  const LabelLine({
    this.bestBy,
    this.itemName,
    this.lotCode,
    required this.qty,
    required this.sku,
  });

  factory LabelLine.fromJson(Map<String, dynamic> json) => LabelLine(
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        if (itemName != null) 'itemName': itemName,
        if (lotCode != null) 'lotCode': lotCode,
        'qty': qty,
        'sku': sku,
      };
}

class LaborPlan {
  final int breakMinutes;
  final DateTime computedAt;
  final String from;
  /// What it was over the last four weeks (§21.2), for comparison; none without timed work
  final double? historicalUtilization;
  final List<ShiftPlan> shifts;
  final String to;
  /// Hours of known work that falls in no shift of the period (no shift scheduled for it)
  final double unplacedHours;
  /// The utilization the plan assumes, as a percentage
  final double utilization;
  final int warehouseId;

  const LaborPlan({
    required this.breakMinutes,
    required this.computedAt,
    required this.from,
    this.historicalUtilization,
    required this.shifts,
    required this.to,
    required this.unplacedHours,
    required this.utilization,
    required this.warehouseId,
  });

  factory LaborPlan.fromJson(Map<String, dynamic> json) => LaborPlan(
        breakMinutes: (json['breakMinutes'] as num).toInt(),
        computedAt: DateTime.parse(json['computedAt'] as String),
        from: json['from'] as String,
        historicalUtilization: json['historicalUtilization'] == null ? null : (json['historicalUtilization'] as num).toDouble(),
        shifts: (json['shifts'] as List<dynamic>).map((e) => ShiftPlan.fromJson(e as Map<String, dynamic>)).toList(),
        to: json['to'] as String,
        unplacedHours: (json['unplacedHours'] as num).toDouble(),
        utilization: (json['utilization'] as num).toDouble(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'breakMinutes': breakMinutes,
        'computedAt': computedAt.toUtc().toIso8601String(),
        'from': from,
        if (historicalUtilization != null) 'historicalUtilization': historicalUtilization,
        'shifts': shifts.map((e) => e.toJson()).toList(),
        'to': to,
        'unplacedHours': unplacedHours,
        'utilization': utilization,
        'warehouseId': warehouseId,
      };
}

class LaborStandard {
  final double baseSeconds;
  final DateTime effectiveFrom;
  final DateTime? endedAt;
  final int id;
  final String kind;
  /// Seconds per metre walked
  final double perDistanceSeconds;
  final double perLineSeconds;
  final double perUnitSeconds;
  /// HISTORICAL: the tasks it was worked out from; 0 for a starting point
  final int samples;
  /// ENGINEERED or HISTORICAL
  final String source;
  /// 0: every warehouse
  final int warehouseId;

  const LaborStandard({
    required this.baseSeconds,
    required this.effectiveFrom,
    this.endedAt,
    required this.id,
    required this.kind,
    required this.perDistanceSeconds,
    required this.perLineSeconds,
    required this.perUnitSeconds,
    required this.samples,
    required this.source,
    required this.warehouseId,
  });

  factory LaborStandard.fromJson(Map<String, dynamic> json) => LaborStandard(
        baseSeconds: (json['baseSeconds'] as num).toDouble(),
        effectiveFrom: DateTime.parse(json['effectiveFrom'] as String),
        endedAt: json['endedAt'] == null ? null : DateTime.parse(json['endedAt'] as String),
        id: (json['id'] as num).toInt(),
        kind: json['kind'] as String,
        perDistanceSeconds: (json['perDistanceSeconds'] as num).toDouble(),
        perLineSeconds: (json['perLineSeconds'] as num).toDouble(),
        perUnitSeconds: (json['perUnitSeconds'] as num).toDouble(),
        samples: (json['samples'] as num).toInt(),
        source: json['source'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'baseSeconds': baseSeconds,
        'effectiveFrom': effectiveFrom.toUtc().toIso8601String(),
        if (endedAt != null) 'endedAt': endedAt?.toUtc().toIso8601String(),
        'id': id,
        'kind': kind,
        'perDistanceSeconds': perDistanceSeconds,
        'perLineSeconds': perLineSeconds,
        'perUnitSeconds': perUnitSeconds,
        'samples': samples,
        'source': source,
        'warehouseId': warehouseId,
      };
}

/// A manager's (ENGINEERED) standard for a kind (`PUT /labor/standards`).
class LaborStandardDto {
  final double? baseSeconds;
  /// Remove the engineered standard: the historical one applies again
  final bool? clear;
  final String kind;
  final double? perDistanceSeconds;
  final double? perLineSeconds;
  final double? perUnitSeconds;
  /// 0: every warehouse
  final int? warehouseId;

  const LaborStandardDto({
    this.baseSeconds,
    this.clear,
    required this.kind,
    this.perDistanceSeconds,
    this.perLineSeconds,
    this.perUnitSeconds,
    this.warehouseId,
  });

  factory LaborStandardDto.fromJson(Map<String, dynamic> json) => LaborStandardDto(
        baseSeconds: json['baseSeconds'] == null ? null : (json['baseSeconds'] as num).toDouble(),
        clear: json['clear'] == null ? null : json['clear'] as bool,
        kind: json['kind'] as String,
        perDistanceSeconds: json['perDistanceSeconds'] == null ? null : (json['perDistanceSeconds'] as num).toDouble(),
        perLineSeconds: json['perLineSeconds'] == null ? null : (json['perLineSeconds'] as num).toDouble(),
        perUnitSeconds: json['perUnitSeconds'] == null ? null : (json['perUnitSeconds'] as num).toDouble(),
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (baseSeconds != null) 'baseSeconds': baseSeconds,
        if (clear != null) 'clear': clear,
        'kind': kind,
        if (perDistanceSeconds != null) 'perDistanceSeconds': perDistanceSeconds,
        if (perLineSeconds != null) 'perLineSeconds': perLineSeconds,
        if (perUnitSeconds != null) 'perUnitSeconds': perUnitSeconds,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// The standards for a warehouse: the one in use for each kind, and every one there has been
/// (its own and the all-warehouse ones), newest first.
class LaborStandards {
  final List<LaborStandard> history;
  final List<LaborStandard> inUse;
  final int warehouseId;

  const LaborStandards({
    required this.history,
    required this.inUse,
    required this.warehouseId,
  });

  factory LaborStandards.fromJson(Map<String, dynamic> json) => LaborStandards(
        history: (json['history'] as List<dynamic>).map((e) => LaborStandard.fromJson(e as Map<String, dynamic>)).toList(),
        inUse: (json['inUse'] as List<dynamic>).map((e) => LaborStandard.fromJson(e as Map<String, dynamic>)).toList(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'history': history.map((e) => e.toJson()).toList(),
        'inUse': inUse.map((e) => e.toJson()).toList(),
        'warehouseId': warehouseId,
      };
}

/// The check's answer: problems, and the location diff.
class LayoutCheck {
  /// No errors, and no location to be removed is in use
  final bool canPublish;
  final LocationDiff diff;
  final List<Problem> problems;

  const LayoutCheck({
    required this.canPublish,
    required this.diff,
    required this.problems,
  });

  factory LayoutCheck.fromJson(Map<String, dynamic> json) => LayoutCheck(
        canPublish: json['canPublish'] as bool,
        diff: LocationDiff.fromJson(json['diff'] as Map<String, dynamic>),
        problems: (json['problems'] as List<dynamic>).map((e) => Problem.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'canPublish': canPublish,
        'diff': diff.toJson(),
        'problems': problems.map((e) => e.toJson()).toList(),
      };
}

/// A version with its objects.
class LayoutDetail {
  final List<LayoutObject> objects;
  final LayoutVersion version;

  const LayoutDetail({
    required this.objects,
    required this.version,
  });

  factory LayoutDetail.fromJson(Map<String, dynamic> json) => LayoutDetail(
        objects: (json['objects'] as List<dynamic>).map((e) => LayoutObject.fromJson(e as Map<String, dynamic>)).toList(),
        version: LayoutVersion.fromJson(json['version'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'objects': objects.map((e) => e.toJson()).toList(),
        'version': version.toJson(),
      };
}

/// A layout written out to reuse in another building. Links to docks and hand-made locations
/// are dropped on import, and the objects get new keys.
class LayoutExport {
  final int? clearHeight;
  final int floorDepth;
  final int floorWidth;
  /// Always `open-wms-layout`
  final String format;
  /// 1
  final int formatVersion;
  final List<LayoutObject> objects;
  final String units;

  const LayoutExport({
    this.clearHeight,
    required this.floorDepth,
    required this.floorWidth,
    required this.format,
    required this.formatVersion,
    required this.objects,
    required this.units,
  });

  factory LayoutExport.fromJson(Map<String, dynamic> json) => LayoutExport(
        clearHeight: json['clearHeight'] == null ? null : (json['clearHeight'] as num).toInt(),
        floorDepth: (json['floorDepth'] as num).toInt(),
        floorWidth: (json['floorWidth'] as num).toInt(),
        format: json['format'] as String,
        formatVersion: (json['formatVersion'] as num).toInt(),
        objects: (json['objects'] as List<dynamic>).map((e) => LayoutObject.fromJson(e as Map<String, dynamic>)).toList(),
        units: json['units'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (clearHeight != null) 'clearHeight': clearHeight,
        'floorDepth': floorDepth,
        'floorWidth': floorWidth,
        'format': format,
        'formatVersion': formatVersion,
        'objects': objects.map((e) => e.toJson()).toList(),
        'units': units,
      };
}

/// An object on a plan. (x, y) is the top-left of its footprint on the floor, in millimetres;
/// `width` and `depth` are its own size before rotation, so at 90° or 270° the footprint is
/// `depth` wide and `width` deep.
class LayoutObject {
  final int depth;
  final int? height;
  /// ZONE, RACK_RUN, SHELF_UNIT, FLOOR_BLOCK, AISLE, DOCK_DOOR, STAGING_LANE, QUARANTINE_AREA, WALL, COLUMN or SPACE
  final String kind;
  final String? name;
  /// Stays the same when the version is copied, so generated locations keep their rows
  final String objectKey;
  /// The kind's settings (see `Props`)
  final dynamic props;
  /// The storage region of its locations; a generating object without one takes its zone's
  final String? region;
  /// 0, 90, 180 or 270, clockwise
  final int? rotation;
  final int width;
  final int x;
  final int y;

  const LayoutObject({
    required this.depth,
    this.height,
    required this.kind,
    this.name,
    required this.objectKey,
    this.props,
    this.region,
    this.rotation,
    required this.width,
    required this.x,
    required this.y,
  });

  factory LayoutObject.fromJson(Map<String, dynamic> json) => LayoutObject(
        depth: (json['depth'] as num).toInt(),
        height: json['height'] == null ? null : (json['height'] as num).toInt(),
        kind: json['kind'] as String,
        name: json['name'] == null ? null : json['name'] as String,
        objectKey: json['objectKey'] as String,
        props: json['props'],
        region: json['region'] == null ? null : json['region'] as String,
        rotation: json['rotation'] == null ? null : (json['rotation'] as num).toInt(),
        width: (json['width'] as num).toInt(),
        x: (json['x'] as num).toInt(),
        y: (json['y'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'depth': depth,
        if (height != null) 'height': height,
        'kind': kind,
        if (name != null) 'name': name,
        'objectKey': objectKey,
        if (props != null) 'props': props,
        if (region != null) 'region': region,
        if (rotation != null) 'rotation': rotation,
        'width': width,
        'x': x,
        'y': y,
      };
}

/// The size of a warehouse's floor map.
class LayoutSizeDto {
  /// In inches
  final int layoutHeight;
  /// In inches
  final int layoutWidth;

  const LayoutSizeDto({
    required this.layoutHeight,
    required this.layoutWidth,
  });

  factory LayoutSizeDto.fromJson(Map<String, dynamic> json) => LayoutSizeDto(
        layoutHeight: (json['layoutHeight'] as num).toInt(),
        layoutWidth: (json['layoutWidth'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'layoutHeight': layoutHeight,
        'layoutWidth': layoutWidth,
      };
}

/// An object an admin saved to place again.
class LayoutTemplate {
  final int depth;
  final int height;
  final int id;
  final String kind;
  final String name;
  final dynamic props;
  final int warehouseId;
  final int width;

  const LayoutTemplate({
    required this.depth,
    required this.height,
    required this.id,
    required this.kind,
    required this.name,
    this.props,
    required this.warehouseId,
    required this.width,
  });

  factory LayoutTemplate.fromJson(Map<String, dynamic> json) => LayoutTemplate(
        depth: (json['depth'] as num).toInt(),
        height: (json['height'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        kind: json['kind'] as String,
        name: json['name'] as String,
        props: json['props'],
        warehouseId: (json['warehouseId'] as num).toInt(),
        width: (json['width'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'depth': depth,
        'height': height,
        'id': id,
        'kind': kind,
        'name': name,
        if (props != null) 'props': props,
        'warehouseId': warehouseId,
        'width': width,
      };
}

class LayoutTemplateDto {
  final int depth;
  final int? height;
  final String kind;
  final String name;
  final dynamic props;
  final int width;

  const LayoutTemplateDto({
    required this.depth,
    this.height,
    required this.kind,
    required this.name,
    this.props,
    required this.width,
  });

  factory LayoutTemplateDto.fromJson(Map<String, dynamic> json) => LayoutTemplateDto(
        depth: (json['depth'] as num).toInt(),
        height: json['height'] == null ? null : (json['height'] as num).toInt(),
        kind: json['kind'] as String,
        name: json['name'] as String,
        props: json['props'],
        width: (json['width'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'depth': depth,
        if (height != null) 'height': height,
        'kind': kind,
        'name': name,
        if (props != null) 'props': props,
        'width': width,
      };
}

/// A version of a warehouse's layout, without its objects.
class LayoutVersion {
  final int? basedOn;
  /// Millimetres; 0 when not set
  final int clearHeight;
  final DateTime? createdAt;
  final int createdBy;
  /// Millimetres
  final int floorDepth;
  /// Millimetres
  final int floorWidth;
  final int id;
  final String? note;
  final DateTime? publishedAt;
  final int? publishedBy;
  /// Bumped by every draft save; send it back with the next save
  final int revision;
  /// DRAFT, PUBLISHED or ARCHIVED
  final String status;
  /// How sizes are shown: FT or M. They are always stored in millimetres.
  final String units;
  final DateTime? updatedAt;
  final int version;
  final int warehouseId;

  const LayoutVersion({
    this.basedOn,
    required this.clearHeight,
    this.createdAt,
    required this.createdBy,
    required this.floorDepth,
    required this.floorWidth,
    required this.id,
    this.note,
    this.publishedAt,
    this.publishedBy,
    required this.revision,
    required this.status,
    required this.units,
    this.updatedAt,
    required this.version,
    required this.warehouseId,
  });

  factory LayoutVersion.fromJson(Map<String, dynamic> json) => LayoutVersion(
        basedOn: json['basedOn'] == null ? null : (json['basedOn'] as num).toInt(),
        clearHeight: (json['clearHeight'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: (json['createdBy'] as num).toInt(),
        floorDepth: (json['floorDepth'] as num).toInt(),
        floorWidth: (json['floorWidth'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        publishedAt: json['publishedAt'] == null ? null : DateTime.parse(json['publishedAt'] as String),
        publishedBy: json['publishedBy'] == null ? null : (json['publishedBy'] as num).toInt(),
        revision: (json['revision'] as num).toInt(),
        status: json['status'] as String,
        units: json['units'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        version: (json['version'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (basedOn != null) 'basedOn': basedOn,
        'clearHeight': clearHeight,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        'createdBy': createdBy,
        'floorDepth': floorDepth,
        'floorWidth': floorWidth,
        'id': id,
        if (note != null) 'note': note,
        if (publishedAt != null) 'publishedAt': publishedAt?.toUtc().toIso8601String(),
        if (publishedBy != null) 'publishedBy': publishedBy,
        'revision': revision,
        'status': status,
        'units': units,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        'version': version,
        'warehouseId': warehouseId,
      };
}

/// A SKU's stock on hand in one warehouse, from the ledger and from the lots (they should match).
class LedgerBalance {
  final int ledger;
  final int onHand;
  final int warehouseId;

  const LedgerBalance({
    required this.ledger,
    required this.onHand,
    required this.warehouseId,
  });

  factory LedgerBalance.fromJson(Map<String, dynamic> json) => LedgerBalance(
        ledger: (json['ledger'] as num).toInt(),
        onHand: (json['onHand'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'ledger': ledger,
        'onHand': onHand,
        'warehouseId': warehouseId,
      };
}

/// How a value reads: NONE (nothing to flag), OK, WARN or ALERT.
abstract final class Level {
  static const none = 'NONE';
  static const ok = 'OK';
  static const warn = 'WARN';
  static const alert = 'ALERT';
  static const values = <String>[none, ok, warn, alert];
}

/// Who is doing what right now.
class LiveWorker {
  final IndirectActivity? activity;
  /// Clocked in since; none when not clocked in (but working)
  final DateTime? clockedInAt;
  /// Minutes with nothing going on; none while busy
  final int? idleMinutes;
  /// Their last task event, or when they clocked in or ended an activity
  final DateTime? lastEventAt;
  final String name;
  final int? taskId;
  final String? taskKind;
  /// When they started (or resumed) it
  final DateTime? taskSince;
  /// How long it should take, by the standard in use
  final double? taskStandardSeconds;
  final String? taskTitle;
  /// Today so far
  final PerformanceRow today;
  final int userId;

  const LiveWorker({
    this.activity,
    this.clockedInAt,
    this.idleMinutes,
    this.lastEventAt,
    required this.name,
    this.taskId,
    this.taskKind,
    this.taskSince,
    this.taskStandardSeconds,
    this.taskTitle,
    required this.today,
    required this.userId,
  });

  factory LiveWorker.fromJson(Map<String, dynamic> json) => LiveWorker(
        activity: json['activity'] == null ? null : IndirectActivity.fromJson(json['activity'] as Map<String, dynamic>),
        clockedInAt: json['clockedInAt'] == null ? null : DateTime.parse(json['clockedInAt'] as String),
        idleMinutes: json['idleMinutes'] == null ? null : (json['idleMinutes'] as num).toInt(),
        lastEventAt: json['lastEventAt'] == null ? null : DateTime.parse(json['lastEventAt'] as String),
        name: json['name'] as String,
        taskId: json['taskId'] == null ? null : (json['taskId'] as num).toInt(),
        taskKind: json['taskKind'] == null ? null : json['taskKind'] as String,
        taskSince: json['taskSince'] == null ? null : DateTime.parse(json['taskSince'] as String),
        taskStandardSeconds: json['taskStandardSeconds'] == null ? null : (json['taskStandardSeconds'] as num).toDouble(),
        taskTitle: json['taskTitle'] == null ? null : json['taskTitle'] as String,
        today: PerformanceRow.fromJson(json['today'] as Map<String, dynamic>),
        userId: (json['userId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (activity != null) 'activity': activity?.toJson(),
        if (clockedInAt != null) 'clockedInAt': clockedInAt?.toUtc().toIso8601String(),
        if (idleMinutes != null) 'idleMinutes': idleMinutes,
        if (lastEventAt != null) 'lastEventAt': lastEventAt?.toUtc().toIso8601String(),
        'name': name,
        if (taskId != null) 'taskId': taskId,
        if (taskKind != null) 'taskKind': taskKind,
        if (taskSince != null) 'taskSince': taskSince?.toUtc().toIso8601String(),
        if (taskStandardSeconds != null) 'taskStandardSeconds': taskStandardSeconds,
        if (taskTitle != null) 'taskTitle': taskTitle,
        'today': today.toJson(),
        'userId': userId,
      };
}

class Load {
  /// METADATA: Active flag
  final bool? active;
  final DateTime? actualDelivery;
  /// The carrier company bringing or taking the load
  final int? carrierCompanyId;
  /// The carrier's name, for display
  final String? carrierName;
  /// When the load finished (status `COMPLETED`)
  final DateTime? completedAt;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  final int? customerAddressId;
  final int? dockId;
  /// The dock's name, for display
  final String? dockName;
  final DateTime expectedDelivery;
  /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  final int id;
  /// The statuses the load can move to next (see `status.rs`); filled in by the service
  final List<String>? nextStatuses;
  final int? numberOfPallets;
  final String referenceNumber;
  final String status;
  final String type;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  /// The vendor sending a receiving load (design.md §19.2)
  final int? vendorCompanyId;
  /// The vendor's name, for display
  final String? vendorName;
  final int warehouseId;

  const Load({
    this.active,
    this.actualDelivery,
    this.carrierCompanyId,
    this.carrierName,
    this.completedAt,
    this.createdAt,
    this.createdBy,
    this.customerAddressId,
    this.dockId,
    this.dockName,
    required this.expectedDelivery,
    required this.id,
    this.nextStatuses,
    this.numberOfPallets,
    required this.referenceNumber,
    required this.status,
    required this.type,
    this.updatedAt,
    this.updatedBy,
    this.vendorCompanyId,
    this.vendorName,
    required this.warehouseId,
  });

  factory Load.fromJson(Map<String, dynamic> json) => Load(
        active: json['active'] == null ? null : json['active'] as bool,
        actualDelivery: json['actualDelivery'] == null ? null : DateTime.parse(json['actualDelivery'] as String),
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        completedAt: json['completedAt'] == null ? null : DateTime.parse(json['completedAt'] as String),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        customerAddressId: json['customerAddressId'] == null ? null : (json['customerAddressId'] as num).toInt(),
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        expectedDelivery: DateTime.parse(json['expectedDelivery'] as String),
        id: (json['id'] as num).toInt(),
        nextStatuses: json['nextStatuses'] == null ? null : (json['nextStatuses'] as List<dynamic>).map((e) => e as String).toList(),
        numberOfPallets: json['numberOfPallets'] == null ? null : (json['numberOfPallets'] as num).toInt(),
        referenceNumber: json['referenceNumber'] as String,
        status: json['status'] as String,
        type: json['type'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        vendorCompanyId: json['vendorCompanyId'] == null ? null : (json['vendorCompanyId'] as num).toInt(),
        vendorName: json['vendorName'] == null ? null : json['vendorName'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (actualDelivery != null) 'actualDelivery': actualDelivery?.toUtc().toIso8601String(),
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (carrierName != null) 'carrierName': carrierName,
        if (completedAt != null) 'completedAt': completedAt?.toUtc().toIso8601String(),
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        if (customerAddressId != null) 'customerAddressId': customerAddressId,
        if (dockId != null) 'dockId': dockId,
        if (dockName != null) 'dockName': dockName,
        'expectedDelivery': expectedDelivery.toUtc().toIso8601String(),
        'id': id,
        if (nextStatuses != null) 'nextStatuses': nextStatuses,
        if (numberOfPallets != null) 'numberOfPallets': numberOfPallets,
        'referenceNumber': referenceNumber,
        'status': status,
        'type': type,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        if (vendorCompanyId != null) 'vendorCompanyId': vendorCompanyId,
        if (vendorName != null) 'vendorName': vendorName,
        'warehouseId': warehouseId,
      };
}

class LoadCarrierDto {
  /// A carrier company, or null to clear
  final int? carrierCompanyId;

  const LoadCarrierDto({
    this.carrierCompanyId,
  });

  factory LoadCarrierDto.fromJson(Map<String, dynamic> json) => LoadCarrierDto(
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
      };
}

/// Data Transfer Object for Load
class LoadDto {
  /// METADATA: Active flag
  final bool? active;
  /// When the load was actually delivered
  final DateTime? actualDelivery;
  /// The carrier company (`companies.is_carrier`) bringing or taking the load
  final int? carrierCompanyId;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  /// The customer address id where the load is to be delivered or picked up
  final int? customerAddressId;
  /// The dock id where the load is to be delivered or picked up
  final int? dockId;
  /// When the load is expected to be delivered
  final DateTime expectedDelivery;
  /// The unique identifier for the load
  final int? id;
  final int? numberOfPallets;
  /// Customer specified reference number for the load, not guaranteed to be unique
  final String? referenceNumber;
  /// The status of the load (see `LoadStatus`). Ignored on create: new loads are `SCHEDULED`.
  final String? status;
  final String type;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  /// The vendor company (`companies.is_vendor`) sending a receiving load; its receipt report goes to it (design.md §19.2)
  final int? vendorCompanyId;
  /// The warehouse id where the load is to be delivered or picked up
  final int warehouseId;

  const LoadDto({
    this.active,
    this.actualDelivery,
    this.carrierCompanyId,
    this.createdAt,
    this.createdBy,
    this.customerAddressId,
    this.dockId,
    required this.expectedDelivery,
    this.id,
    this.numberOfPallets,
    this.referenceNumber,
    this.status,
    required this.type,
    this.updatedAt,
    this.updatedBy,
    this.vendorCompanyId,
    required this.warehouseId,
  });

  factory LoadDto.fromJson(Map<String, dynamic> json) => LoadDto(
        active: json['active'] == null ? null : json['active'] as bool,
        actualDelivery: json['actualDelivery'] == null ? null : DateTime.parse(json['actualDelivery'] as String),
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        customerAddressId: json['customerAddressId'] == null ? null : (json['customerAddressId'] as num).toInt(),
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        expectedDelivery: DateTime.parse(json['expectedDelivery'] as String),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        numberOfPallets: json['numberOfPallets'] == null ? null : (json['numberOfPallets'] as num).toInt(),
        referenceNumber: json['referenceNumber'] == null ? null : json['referenceNumber'] as String,
        status: json['status'] == null ? null : json['status'] as String,
        type: json['type'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        vendorCompanyId: json['vendorCompanyId'] == null ? null : (json['vendorCompanyId'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (actualDelivery != null) 'actualDelivery': actualDelivery?.toUtc().toIso8601String(),
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        if (customerAddressId != null) 'customerAddressId': customerAddressId,
        if (dockId != null) 'dockId': dockId,
        'expectedDelivery': expectedDelivery.toUtc().toIso8601String(),
        if (id != null) 'id': id,
        if (numberOfPallets != null) 'numberOfPallets': numberOfPallets,
        if (referenceNumber != null) 'referenceNumber': referenceNumber,
        if (status != null) 'status': status,
        'type': type,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        if (vendorCompanyId != null) 'vendorCompanyId': vendorCompanyId,
        'warehouseId': warehouseId,
      };
}

class LoadKpis {
  final int cancelled;
  final int completed;
  /// Open and past their expected time
  final int late;
  /// Neither completed nor cancelled
  final int open;
  /// Loads expected today
  final int total;

  const LoadKpis({
    required this.cancelled,
    required this.completed,
    required this.late,
    required this.open,
    required this.total,
  });

  factory LoadKpis.fromJson(Map<String, dynamic> json) => LoadKpis(
        cancelled: (json['cancelled'] as num).toInt(),
        completed: (json['completed'] as num).toInt(),
        late: (json['late'] as num).toInt(),
        open: (json['open'] as num).toInt(),
        total: (json['total'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'cancelled': cancelled,
        'completed': completed,
        'late': late,
        'open': open,
        'total': total,
      };
}

class LoadLine {
  /// Quantity in pending or picked picks
  final int allocated;
  final int id;
  final int loadId;
  /// The item's name
  final String? name;
  final int? orderId;
  /// The order line this load line ships, if it was planned from an order (design.md §17.2)
  final int? orderLineId;
  final String? orderNumber;
  /// Quantity picked onto pallets
  final int picked;
  final int qty;
  final String sku;

  const LoadLine({
    required this.allocated,
    required this.id,
    required this.loadId,
    this.name,
    this.orderId,
    this.orderLineId,
    this.orderNumber,
    required this.picked,
    required this.qty,
    required this.sku,
  });

  factory LoadLine.fromJson(Map<String, dynamic> json) => LoadLine(
        allocated: (json['allocated'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        loadId: (json['loadId'] as num).toInt(),
        name: json['name'] == null ? null : json['name'] as String,
        orderId: json['orderId'] == null ? null : (json['orderId'] as num).toInt(),
        orderLineId: json['orderLineId'] == null ? null : (json['orderLineId'] as num).toInt(),
        orderNumber: json['orderNumber'] == null ? null : json['orderNumber'] as String,
        picked: (json['picked'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'allocated': allocated,
        'id': id,
        'loadId': loadId,
        if (name != null) 'name': name,
        if (orderId != null) 'orderId': orderId,
        if (orderLineId != null) 'orderLineId': orderLineId,
        if (orderNumber != null) 'orderNumber': orderNumber,
        'picked': picked,
        'qty': qty,
        'sku': sku,
      };
}

/// One SKU and quantity a shipping load must carry.
class LoadLineDto {
  /// A GTIN instead of (or as well as) the SKU: a case barcode gives the item and the case
  final String? gtin;
  /// In `uom`, or the base unit; stored in the base unit
  final int qty;
  /// May be left empty when `gtin` is given
  final String? sku;
  /// The unit the quantity is in (e.g. CS); absent means the item's base unit
  final String? uom;

  const LoadLineDto({
    this.gtin,
    required this.qty,
    this.sku,
    this.uom,
  });

  factory LoadLineDto.fromJson(Map<String, dynamic> json) => LoadLineDto(
        gtin: json['gtin'] == null ? null : json['gtin'] as String,
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] == null ? null : json['sku'] as String,
        uom: json['uom'] == null ? null : json['uom'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (gtin != null) 'gtin': gtin,
        'qty': qty,
        if (sku != null) 'sku': sku,
        if (uom != null) 'uom': uom,
      };
}

/// A load during a shift, with the workers scheduled to it.
class LoadSchedule {
  final String? dockName;
  final DateTime? endTime;
  final DateTime expectedDelivery;
  final int loadId;
  final String loadType;
  final int numberOfPallets;
  final String referenceNumber;
  /// When the work on the load is scheduled to start and end (`None` until scheduled)
  final DateTime? startTime;
  final String status;
  final List<AssignedWorker> workers;

  const LoadSchedule({
    this.dockName,
    this.endTime,
    required this.expectedDelivery,
    required this.loadId,
    required this.loadType,
    required this.numberOfPallets,
    required this.referenceNumber,
    this.startTime,
    required this.status,
    required this.workers,
  });

  factory LoadSchedule.fromJson(Map<String, dynamic> json) => LoadSchedule(
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        endTime: json['endTime'] == null ? null : DateTime.parse(json['endTime'] as String),
        expectedDelivery: DateTime.parse(json['expectedDelivery'] as String),
        loadId: (json['loadId'] as num).toInt(),
        loadType: json['loadType'] as String,
        numberOfPallets: (json['numberOfPallets'] as num).toInt(),
        referenceNumber: json['referenceNumber'] as String,
        startTime: json['startTime'] == null ? null : DateTime.parse(json['startTime'] as String),
        status: json['status'] as String,
        workers: (json['workers'] as List<dynamic>).map((e) => AssignedWorker.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        if (dockName != null) 'dockName': dockName,
        if (endTime != null) 'endTime': endTime?.toUtc().toIso8601String(),
        'expectedDelivery': expectedDelivery.toUtc().toIso8601String(),
        'loadId': loadId,
        'loadType': loadType,
        'numberOfPallets': numberOfPallets,
        'referenceNumber': referenceNumber,
        if (startTime != null) 'startTime': startTime?.toUtc().toIso8601String(),
        'status': status,
        'workers': workers.map((e) => e.toJson()).toList(),
      };
}

/// Moves a load to another status.
class LoadStatusDto {
  /// SCHEDULED, IN_TRANSIT, PICKING, AT_DOCK, UNLOADING, LOADING, COMPLETED or CANCELLED
  final String status;

  const LoadStatusDto({
    required this.status,
  });

  factory LoadStatusDto.fromJson(Map<String, dynamic> json) => LoadStatusDto(
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        'status': status,
      };
}

class LoadVendorDto {
  /// A vendor company, or null to clear
  final int? vendorCompanyId;

  const LoadVendorDto({
    this.vendorCompanyId,
  });

  factory LoadVendorDto.fromJson(Map<String, dynamic> json) => LoadVendorDto(
        vendorCompanyId: json['vendorCompanyId'] == null ? null : (json['vendorCompanyId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (vendorCompanyId != null) 'vendorCompanyId': vendorCompanyId,
      };
}

/// Location attributes slotting uses, set in bulk.
class LocationAttributesDto {
  /// CSV with a header: `location` (name or scan code) and any of `level_height`, `max_weight`,
  /// `slottable` (true/false), `pick_sequence`. An empty cell clears the value.
  final String csv;
  final int warehouseId;

  const LocationAttributesDto({
    required this.csv,
    required this.warehouseId,
  });

  factory LocationAttributesDto.fromJson(Map<String, dynamic> json) => LocationAttributesDto(
        csv: json['csv'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'csv': csv,
        'warehouseId': warehouseId,
      };
}

/// A location's travel cost, as the UI shows it.
class LocationCost {
  /// Distance to the nearest outbound dock (MAP) or pick sequence (SEQUENCE); null when unknown
  final double? base;
  /// base + goldenPenalty; null when the base is unknown
  final double? cost;
  final String? faceSku;
  final double goldenPenalty;
  final bool? inGoldenZone;
  final double? levelHeight;
  final double? maxWeight;
  final String name;
  final bool slottable;
  final int storageId;
  final String? storageRegion;

  const LocationCost({
    this.base,
    this.cost,
    this.faceSku,
    required this.goldenPenalty,
    this.inGoldenZone,
    this.levelHeight,
    this.maxWeight,
    required this.name,
    required this.slottable,
    required this.storageId,
    this.storageRegion,
  });

  factory LocationCost.fromJson(Map<String, dynamic> json) => LocationCost(
        base: json['base'] == null ? null : (json['base'] as num).toDouble(),
        cost: json['cost'] == null ? null : (json['cost'] as num).toDouble(),
        faceSku: json['faceSku'] == null ? null : json['faceSku'] as String,
        goldenPenalty: (json['goldenPenalty'] as num).toDouble(),
        inGoldenZone: json['inGoldenZone'] == null ? null : json['inGoldenZone'] as bool,
        levelHeight: json['levelHeight'] == null ? null : (json['levelHeight'] as num).toDouble(),
        maxWeight: json['maxWeight'] == null ? null : (json['maxWeight'] as num).toDouble(),
        name: json['name'] as String,
        slottable: json['slottable'] as bool,
        storageId: (json['storageId'] as num).toInt(),
        storageRegion: json['storageRegion'] == null ? null : json['storageRegion'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (base != null) 'base': base,
        if (cost != null) 'cost': cost,
        if (faceSku != null) 'faceSku': faceSku,
        'goldenPenalty': goldenPenalty,
        if (inGoldenZone != null) 'inGoldenZone': inGoldenZone,
        if (levelHeight != null) 'levelHeight': levelHeight,
        if (maxWeight != null) 'maxWeight': maxWeight,
        'name': name,
        'slottable': slottable,
        'storageId': storageId,
        if (storageRegion != null) 'storageRegion': storageRegion,
      };
}

/// What publishing would do to the warehouse's locations.
class LocationDiff {
  final List<DiffAdded> added;
  final List<DiffChanged> changed;
  final List<DiffRemoved> removed;
  /// Locations that keep their row and change nothing
  final int unchanged;

  const LocationDiff({
    required this.added,
    required this.changed,
    required this.removed,
    required this.unchanged,
  });

  factory LocationDiff.fromJson(Map<String, dynamic> json) => LocationDiff(
        added: (json['added'] as List<dynamic>).map((e) => DiffAdded.fromJson(e as Map<String, dynamic>)).toList(),
        changed: (json['changed'] as List<dynamic>).map((e) => DiffChanged.fromJson(e as Map<String, dynamic>)).toList(),
        removed: (json['removed'] as List<dynamic>).map((e) => DiffRemoved.fromJson(e as Map<String, dynamic>)).toList(),
        unchanged: (json['unchanged'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'added': added.map((e) => e.toJson()).toList(),
        'changed': changed.map((e) => e.toJson()).toList(),
        'removed': removed.map((e) => e.toJson()).toList(),
        'unchanged': unchanged,
      };
}

/// One location's value.
class LocationOverlay {
  /// The value in words, e.g. "3 of 4 pallets", "expires in 5 days"
  final String label;
  final String level;
  final String name;
  /// The layout object it belongs to: the one that generated it, or the SPACE object it is placed as
  final String? objectKey;
  final SlotRef? slot;
  final int storageId;
  final double value;

  const LocationOverlay({
    required this.label,
    required this.level,
    required this.name,
    this.objectKey,
    this.slot,
    required this.storageId,
    required this.value,
  });

  factory LocationOverlay.fromJson(Map<String, dynamic> json) => LocationOverlay(
        label: json['label'] as String,
        level: json['level'] as String,
        name: json['name'] as String,
        objectKey: json['objectKey'] == null ? null : json['objectKey'] as String,
        slot: json['slot'] == null ? null : SlotRef.fromJson(json['slot'] as Map<String, dynamic>),
        storageId: (json['storageId'] as num).toInt(),
        value: (json['value'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'label': label,
        'level': level,
        'name': name,
        if (objectKey != null) 'objectKey': objectKey,
        if (slot != null) 'slot': slot?.toJson(),
        'storageId': storageId,
        'value': value,
      };
}

/// One location's use.
class LocationSpace {
  /// Shelf volume; null when the location's size isn't known
  final double? cubeCapacity;
  /// Base units stored here whose size isn't known (not in `cubeUsed`)
  final int cubeUnknownUnits;
  final double cubeUsed;
  final bool empty;
  final String name;
  final int positionsCapacity;
  final int positionsUsed;
  final String spaceType;
  final int storageId;
  /// '' when not set
  final String storageRegion;
  /// Base units stored here whose weight isn't known
  final int weightUnknownUnits;
  final double weightUsed;

  const LocationSpace({
    this.cubeCapacity,
    required this.cubeUnknownUnits,
    required this.cubeUsed,
    required this.empty,
    required this.name,
    required this.positionsCapacity,
    required this.positionsUsed,
    required this.spaceType,
    required this.storageId,
    required this.storageRegion,
    required this.weightUnknownUnits,
    required this.weightUsed,
  });

  factory LocationSpace.fromJson(Map<String, dynamic> json) => LocationSpace(
        cubeCapacity: json['cubeCapacity'] == null ? null : (json['cubeCapacity'] as num).toDouble(),
        cubeUnknownUnits: (json['cubeUnknownUnits'] as num).toInt(),
        cubeUsed: (json['cubeUsed'] as num).toDouble(),
        empty: json['empty'] as bool,
        name: json['name'] as String,
        positionsCapacity: (json['positionsCapacity'] as num).toInt(),
        positionsUsed: (json['positionsUsed'] as num).toInt(),
        spaceType: json['spaceType'] as String,
        storageId: (json['storageId'] as num).toInt(),
        storageRegion: json['storageRegion'] as String,
        weightUnknownUnits: (json['weightUnknownUnits'] as num).toInt(),
        weightUsed: (json['weightUsed'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (cubeCapacity != null) 'cubeCapacity': cubeCapacity,
        'cubeUnknownUnits': cubeUnknownUnits,
        'cubeUsed': cubeUsed,
        'empty': empty,
        'name': name,
        'positionsCapacity': positionsCapacity,
        'positionsUsed': positionsUsed,
        'spaceType': spaceType,
        'storageId': storageId,
        'storageRegion': storageRegion,
        'weightUnknownUnits': weightUnknownUnits,
        'weightUsed': weightUsed,
      };
}

class LoginRequestDto {
  final String password;
  final String username;

  const LoginRequestDto({
    required this.password,
    required this.username,
  });

  factory LoginRequestDto.fromJson(Map<String, dynamic> json) => LoginRequestDto(
        password: json['password'] as String,
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        'password': password,
        'username': username,
      };
}

class LoginResponseDto {
  /// Seconds until the access token expires: refresh before then.
  final int expiresIn;
  /// What the user may do (design.md §15.2)
  final List<String> permissions;
  /// The refresh token, for handhelds and other API clients; the web app gets it as an
  /// HttpOnly cookie instead (design.md §24.1).
  final String? refreshToken;
  final String status;
  /// The tenant the token is for
  final String tenant;
  final String token;
  final User user;

  const LoginResponseDto({
    required this.expiresIn,
    required this.permissions,
    this.refreshToken,
    required this.status,
    required this.tenant,
    required this.token,
    required this.user,
  });

  factory LoginResponseDto.fromJson(Map<String, dynamic> json) => LoginResponseDto(
        expiresIn: (json['expiresIn'] as num).toInt(),
        permissions: (json['permissions'] as List<dynamic>).map((e) => e as String).toList(),
        refreshToken: json['refreshToken'] == null ? null : json['refreshToken'] as String,
        status: json['status'] as String,
        tenant: json['tenant'] as String,
        token: json['token'] as String,
        user: User.fromJson(json['user'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'expiresIn': expiresIn,
        'permissions': permissions,
        if (refreshToken != null) 'refreshToken': refreshToken,
        'status': status,
        'tenant': tenant,
        'token': token,
        'user': user.toJson(),
      };
}

class Lot {
  /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  final int id;
  final DateTime? itemBestByDate;
  final int itemQty;
  final int palletId;
  final String? scanCode;
  final String sku;
  final String status;
  final int? storageId;
  final int? warehouseId;

  const Lot({
    required this.id,
    this.itemBestByDate,
    required this.itemQty,
    required this.palletId,
    this.scanCode,
    required this.sku,
    required this.status,
    this.storageId,
    this.warehouseId,
  });

  factory Lot.fromJson(Map<String, dynamic> json) => Lot(
        id: (json['id'] as num).toInt(),
        itemBestByDate: json['itemBestByDate'] == null ? null : DateTime.parse(json['itemBestByDate'] as String),
        itemQty: (json['itemQty'] as num).toInt(),
        palletId: (json['palletId'] as num).toInt(),
        scanCode: json['scanCode'] == null ? null : json['scanCode'] as String,
        sku: json['sku'] as String,
        status: json['status'] as String,
        storageId: json['storageId'] == null ? null : (json['storageId'] as num).toInt(),
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        if (itemBestByDate != null) 'itemBestByDate': itemBestByDate?.toUtc().toIso8601String(),
        'itemQty': itemQty,
        'palletId': palletId,
        if (scanCode != null) 'scanCode': scanCode,
        'sku': sku,
        'status': status,
        if (storageId != null) 'storageId': storageId,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// What arrived of one expected lot.
class LotCountDto {
  /// Why they are damaged (needed with `qtyDamaged`), e.g. "Crushed"
  final String? damageReason;
  /// The damaged units' serials (FULL items with `qtyDamaged`)
  final List<String>? damagedSerials;
  final int lotId;
  final String? note;
  /// Damaged units; they are split off onto their own lot, on a DAMAGE hold
  final int? qtyDamaged;
  /// Good units received
  final int qtyReceived;
  /// For items tracked by serial from receipt (FULL): the serials that arrived, good and
  /// damaged. Not needed when every registered serial arrived.
  final List<String>? serials;

  const LotCountDto({
    this.damageReason,
    this.damagedSerials,
    required this.lotId,
    this.note,
    this.qtyDamaged,
    required this.qtyReceived,
    this.serials,
  });

  factory LotCountDto.fromJson(Map<String, dynamic> json) => LotCountDto(
        damageReason: json['damageReason'] == null ? null : json['damageReason'] as String,
        damagedSerials: json['damagedSerials'] == null ? null : (json['damagedSerials'] as List<dynamic>).map((e) => e as String).toList(),
        lotId: (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        qtyDamaged: json['qtyDamaged'] == null ? null : (json['qtyDamaged'] as num).toInt(),
        qtyReceived: (json['qtyReceived'] as num).toInt(),
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
      );

  Map<String, dynamic> toJson() => {
        if (damageReason != null) 'damageReason': damageReason,
        if (damagedSerials != null) 'damagedSerials': damagedSerials,
        'lotId': lotId,
        if (note != null) 'note': note,
        if (qtyDamaged != null) 'qtyDamaged': qtyDamaged,
        'qtyReceived': qtyReceived,
        if (serials != null) 'serials': serials,
      };
}

class LotDto {
  /// A GTIN instead of (or as well as) the SKU: a case barcode gives the item and the case
  final String? gtin;
  /// Why the lot is on hold, if it is (responses only; design.md §16.4)
  final List<String>? holds;
  /// Always set in a response (design.md §24.4)
  final int id;
  final DateTime? itemBestByDate;
  /// In `uom`, or the base unit; stored in the base unit
  final int itemQty;
  final int? palletId;
  /// The quantity in the item's units, e.g. "3 CS + 4 EA" (responses only)
  final String? qtyDisplay;
  final String? scanCode;
  /// May be left empty when `gtin` is given
  final String? sku;
  final String? status;
  final int? storageId;
  /// What one base unit cost (design.md §16.10); absent means the item's standard cost
  final double? unitCost;
  /// The unit the quantity is in (e.g. CS); absent means the item's base unit
  final String? uom;
  final int? warehouseId;

  const LotDto({
    this.gtin,
    this.holds,
    required this.id,
    this.itemBestByDate,
    required this.itemQty,
    this.palletId,
    this.qtyDisplay,
    this.scanCode,
    this.sku,
    this.status,
    this.storageId,
    this.unitCost,
    this.uom,
    this.warehouseId,
  });

  factory LotDto.fromJson(Map<String, dynamic> json) => LotDto(
        gtin: json['gtin'] == null ? null : json['gtin'] as String,
        holds: json['holds'] == null ? null : (json['holds'] as List<dynamic>).map((e) => e as String).toList(),
        id: (json['id'] as num).toInt(),
        itemBestByDate: json['itemBestByDate'] == null ? null : DateTime.parse(json['itemBestByDate'] as String),
        itemQty: (json['itemQty'] as num).toInt(),
        palletId: json['palletId'] == null ? null : (json['palletId'] as num).toInt(),
        qtyDisplay: json['qtyDisplay'] == null ? null : json['qtyDisplay'] as String,
        scanCode: json['scanCode'] == null ? null : json['scanCode'] as String,
        sku: json['sku'] == null ? null : json['sku'] as String,
        status: json['status'] == null ? null : json['status'] as String,
        storageId: json['storageId'] == null ? null : (json['storageId'] as num).toInt(),
        unitCost: json['unitCost'] == null ? null : (json['unitCost'] as num).toDouble(),
        uom: json['uom'] == null ? null : json['uom'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (gtin != null) 'gtin': gtin,
        if (holds != null) 'holds': holds,
        'id': id,
        if (itemBestByDate != null) 'itemBestByDate': itemBestByDate?.toUtc().toIso8601String(),
        'itemQty': itemQty,
        if (palletId != null) 'palletId': palletId,
        if (qtyDisplay != null) 'qtyDisplay': qtyDisplay,
        if (scanCode != null) 'scanCode': scanCode,
        if (sku != null) 'sku': sku,
        if (status != null) 'status': status,
        if (storageId != null) 'storageId': storageId,
        if (unitCost != null) 'unitCost': unitCost,
        if (uom != null) 'uom': uom,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// A load's manifest: for a shipping load it is also the bill of lading (the warehouse ships to
/// the customer); for a receiving load the warehouse is the consignee.
class Manifest {
  final ManifestAddress? customer;
  final List<ManifestLine> lines;
  final ManifestLoad load;
  final int totalPallets;
  final int totalUnits;
  final double? totalWeight;
  final ManifestAddress? warehouse;

  const Manifest({
    this.customer,
    required this.lines,
    required this.load,
    required this.totalPallets,
    required this.totalUnits,
    this.totalWeight,
    this.warehouse,
  });

  factory Manifest.fromJson(Map<String, dynamic> json) => Manifest(
        customer: json['customer'] == null ? null : ManifestAddress.fromJson(json['customer'] as Map<String, dynamic>),
        lines: (json['lines'] as List<dynamic>).map((e) => ManifestLine.fromJson(e as Map<String, dynamic>)).toList(),
        load: ManifestLoad.fromJson(json['load'] as Map<String, dynamic>),
        totalPallets: (json['totalPallets'] as num).toInt(),
        totalUnits: (json['totalUnits'] as num).toInt(),
        totalWeight: json['totalWeight'] == null ? null : (json['totalWeight'] as num).toDouble(),
        warehouse: json['warehouse'] == null ? null : ManifestAddress.fromJson(json['warehouse'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        if (customer != null) 'customer': customer?.toJson(),
        'lines': lines.map((e) => e.toJson()).toList(),
        'load': load.toJson(),
        'totalPallets': totalPallets,
        'totalUnits': totalUnits,
        if (totalWeight != null) 'totalWeight': totalWeight,
        if (warehouse != null) 'warehouse': warehouse?.toJson(),
      };
}

class ManifestAddress {
  final String? city;
  final String? contactName;
  final String? contactPhone;
  final String? country;
  final String? name;
  final String? postalCode;
  final String? state;
  final String? street1;
  final String? street2;

  const ManifestAddress({
    this.city,
    this.contactName,
    this.contactPhone,
    this.country,
    this.name,
    this.postalCode,
    this.state,
    this.street1,
    this.street2,
  });

  factory ManifestAddress.fromJson(Map<String, dynamic> json) => ManifestAddress(
        city: json['city'] == null ? null : json['city'] as String,
        contactName: json['contactName'] == null ? null : json['contactName'] as String,
        contactPhone: json['contactPhone'] == null ? null : json['contactPhone'] as String,
        country: json['country'] == null ? null : json['country'] as String,
        name: json['name'] == null ? null : json['name'] as String,
        postalCode: json['postalCode'] == null ? null : json['postalCode'] as String,
        state: json['state'] == null ? null : json['state'] as String,
        street1: json['street1'] == null ? null : json['street1'] as String,
        street2: json['street2'] == null ? null : json['street2'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (city != null) 'city': city,
        if (contactName != null) 'contactName': contactName,
        if (contactPhone != null) 'contactPhone': contactPhone,
        if (country != null) 'country': country,
        if (name != null) 'name': name,
        if (postalCode != null) 'postalCode': postalCode,
        if (state != null) 'state': state,
        if (street1 != null) 'street1': street1,
        if (street2 != null) 'street2': street2,
      };
}

class ManifestDto {
  /// As on the labels, e.g. USPS or UPS
  final String carrier;
  final int warehouseId;

  const ManifestDto({
    required this.carrier,
    required this.warehouseId,
  });

  factory ManifestDto.fromJson(Map<String, dynamic> json) => ManifestDto(
        carrier: json['carrier'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'carrier': carrier,
        'warehouseId': warehouseId,
      };
}

class ManifestLine {
  final DateTime? bestBy;
  final int lotId;
  final String? name;
  final int palletId;
  final String? palletScanCode;
  final int qty;
  final String sku;
  final String status;
  final String? uom;
  /// Unit weight × quantity, when the item has a weight
  final double? weight;

  const ManifestLine({
    this.bestBy,
    required this.lotId,
    this.name,
    required this.palletId,
    this.palletScanCode,
    required this.qty,
    required this.sku,
    required this.status,
    this.uom,
    this.weight,
  });

  factory ManifestLine.fromJson(Map<String, dynamic> json) => ManifestLine(
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        lotId: (json['lotId'] as num).toInt(),
        name: json['name'] == null ? null : json['name'] as String,
        palletId: (json['palletId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
        status: json['status'] as String,
        uom: json['uom'] == null ? null : json['uom'] as String,
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        'lotId': lotId,
        if (name != null) 'name': name,
        'palletId': palletId,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'qty': qty,
        'sku': sku,
        'status': status,
        if (uom != null) 'uom': uom,
        if (weight != null) 'weight': weight,
      };
}

class ManifestLoad {
  final DateTime? actualDelivery;
  /// The carrier (design.md §15.6)
  final String? carrierName;
  final DateTime? completedAt;
  final String? dockName;
  final DateTime? expectedDelivery;
  final int id;
  final String loadType;
  final String? referenceNumber;
  final String status;

  const ManifestLoad({
    this.actualDelivery,
    this.carrierName,
    this.completedAt,
    this.dockName,
    this.expectedDelivery,
    required this.id,
    required this.loadType,
    this.referenceNumber,
    required this.status,
  });

  factory ManifestLoad.fromJson(Map<String, dynamic> json) => ManifestLoad(
        actualDelivery: json['actualDelivery'] == null ? null : DateTime.parse(json['actualDelivery'] as String),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        completedAt: json['completedAt'] == null ? null : DateTime.parse(json['completedAt'] as String),
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        expectedDelivery: json['expectedDelivery'] == null ? null : DateTime.parse(json['expectedDelivery'] as String),
        id: (json['id'] as num).toInt(),
        loadType: json['loadType'] as String,
        referenceNumber: json['referenceNumber'] == null ? null : json['referenceNumber'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (actualDelivery != null) 'actualDelivery': actualDelivery?.toUtc().toIso8601String(),
        if (carrierName != null) 'carrierName': carrierName,
        if (completedAt != null) 'completedAt': completedAt?.toUtc().toIso8601String(),
        if (dockName != null) 'dockName': dockName,
        if (expectedDelivery != null) 'expectedDelivery': expectedDelivery?.toUtc().toIso8601String(),
        'id': id,
        'loadType': loadType,
        if (referenceNumber != null) 'referenceNumber': referenceNumber,
        'status': status,
      };
}

class Mantainance {
  /// METADATA: Active flag
  final bool? active;
  final DateTime? assignedAt;
  final int? assignedBy;
  final int? assignedTo;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  final String description;
  /// Whether a photo was attached (`GET /api/maintenance/{id}/photo`)
  final bool hasPhoto;
  final int id;
  final String issueType;
  final String priority;
  final DateTime? resolvedAt;
  final int? resolvedBy;
  final String? resolvedNotes;
  final String status;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  final int warehouseId;

  const Mantainance({
    this.active,
    this.assignedAt,
    this.assignedBy,
    this.assignedTo,
    this.createdAt,
    this.createdBy,
    required this.description,
    required this.hasPhoto,
    required this.id,
    required this.issueType,
    required this.priority,
    this.resolvedAt,
    this.resolvedBy,
    this.resolvedNotes,
    required this.status,
    this.updatedAt,
    this.updatedBy,
    required this.warehouseId,
  });

  factory Mantainance.fromJson(Map<String, dynamic> json) => Mantainance(
        active: json['active'] == null ? null : json['active'] as bool,
        assignedAt: json['assignedAt'] == null ? null : DateTime.parse(json['assignedAt'] as String),
        assignedBy: json['assignedBy'] == null ? null : (json['assignedBy'] as num).toInt(),
        assignedTo: json['assignedTo'] == null ? null : (json['assignedTo'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        description: json['description'] as String,
        hasPhoto: json['hasPhoto'] as bool,
        id: (json['id'] as num).toInt(),
        issueType: json['issueType'] as String,
        priority: json['priority'] as String,
        resolvedAt: json['resolvedAt'] == null ? null : DateTime.parse(json['resolvedAt'] as String),
        resolvedBy: json['resolvedBy'] == null ? null : (json['resolvedBy'] as num).toInt(),
        resolvedNotes: json['resolvedNotes'] == null ? null : json['resolvedNotes'] as String,
        status: json['status'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (assignedAt != null) 'assignedAt': assignedAt?.toUtc().toIso8601String(),
        if (assignedBy != null) 'assignedBy': assignedBy,
        if (assignedTo != null) 'assignedTo': assignedTo,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'description': description,
        'hasPhoto': hasPhoto,
        'id': id,
        'issueType': issueType,
        'priority': priority,
        if (resolvedAt != null) 'resolvedAt': resolvedAt?.toUtc().toIso8601String(),
        if (resolvedBy != null) 'resolvedBy': resolvedBy,
        if (resolvedNotes != null) 'resolvedNotes': resolvedNotes,
        'status': status,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'warehouseId': warehouseId,
      };
}

class MantainanceDto {
  /// METADATA: Active flag
  final bool? active;
  final DateTime? assignedAt;
  final int? assignedBy;
  final int? assignedTo;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  final String description;
  final int? id;
  final String issueType;
  final String priority;
  final DateTime? resolvedAt;
  final int? resolvedBy;
  final String? resolvedNotes;
  /// Ignored on create: new issues are always `OPEN`.
  final String? status;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  final int warehouseId;

  const MantainanceDto({
    this.active,
    this.assignedAt,
    this.assignedBy,
    this.assignedTo,
    this.createdAt,
    this.createdBy,
    required this.description,
    this.id,
    required this.issueType,
    required this.priority,
    this.resolvedAt,
    this.resolvedBy,
    this.resolvedNotes,
    this.status,
    this.updatedAt,
    this.updatedBy,
    required this.warehouseId,
  });

  factory MantainanceDto.fromJson(Map<String, dynamic> json) => MantainanceDto(
        active: json['active'] == null ? null : json['active'] as bool,
        assignedAt: json['assignedAt'] == null ? null : DateTime.parse(json['assignedAt'] as String),
        assignedBy: json['assignedBy'] == null ? null : (json['assignedBy'] as num).toInt(),
        assignedTo: json['assignedTo'] == null ? null : (json['assignedTo'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        description: json['description'] as String,
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        issueType: json['issueType'] as String,
        priority: json['priority'] as String,
        resolvedAt: json['resolvedAt'] == null ? null : DateTime.parse(json['resolvedAt'] as String),
        resolvedBy: json['resolvedBy'] == null ? null : (json['resolvedBy'] as num).toInt(),
        resolvedNotes: json['resolvedNotes'] == null ? null : json['resolvedNotes'] as String,
        status: json['status'] == null ? null : json['status'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (assignedAt != null) 'assignedAt': assignedAt?.toUtc().toIso8601String(),
        if (assignedBy != null) 'assignedBy': assignedBy,
        if (assignedTo != null) 'assignedTo': assignedTo,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'description': description,
        if (id != null) 'id': id,
        'issueType': issueType,
        'priority': priority,
        if (resolvedAt != null) 'resolvedAt': resolvedAt?.toUtc().toIso8601String(),
        if (resolvedBy != null) 'resolvedBy': resolvedBy,
        if (resolvedNotes != null) 'resolvedNotes': resolvedNotes,
        if (status != null) 'status': status,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'warehouseId': warehouseId,
      };
}

/// A storage space as drawn on the map.
class MapStorage {
  final int capacity;
  final int id;
  /// The layout object it was generated from, if any (design.md §25)
  final String? layoutObjectKey;
  final int? mapHeight;
  final int? mapWidth;
  final int? mapX;
  final int? mapY;
  final String name;
  /// Pallets stored in it now
  final int occupied;
  final String scanCode;
  final String? spaceType;
  final String? storageRegion;
  final double? temperature;

  const MapStorage({
    required this.capacity,
    required this.id,
    this.layoutObjectKey,
    this.mapHeight,
    this.mapWidth,
    this.mapX,
    this.mapY,
    required this.name,
    required this.occupied,
    required this.scanCode,
    this.spaceType,
    this.storageRegion,
    this.temperature,
  });

  factory MapStorage.fromJson(Map<String, dynamic> json) => MapStorage(
        capacity: (json['capacity'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        layoutObjectKey: json['layoutObjectKey'] == null ? null : json['layoutObjectKey'] as String,
        mapHeight: json['mapHeight'] == null ? null : (json['mapHeight'] as num).toInt(),
        mapWidth: json['mapWidth'] == null ? null : (json['mapWidth'] as num).toInt(),
        mapX: json['mapX'] == null ? null : (json['mapX'] as num).toInt(),
        mapY: json['mapY'] == null ? null : (json['mapY'] as num).toInt(),
        name: json['name'] as String,
        occupied: (json['occupied'] as num).toInt(),
        scanCode: json['scanCode'] as String,
        spaceType: json['spaceType'] == null ? null : json['spaceType'] as String,
        storageRegion: json['storageRegion'] == null ? null : json['storageRegion'] as String,
        temperature: json['temperature'] == null ? null : (json['temperature'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'capacity': capacity,
        'id': id,
        if (layoutObjectKey != null) 'layoutObjectKey': layoutObjectKey,
        if (mapHeight != null) 'mapHeight': mapHeight,
        if (mapWidth != null) 'mapWidth': mapWidth,
        if (mapX != null) 'mapX': mapX,
        if (mapY != null) 'mapY': mapY,
        'name': name,
        'occupied': occupied,
        'scanCode': scanCode,
        if (spaceType != null) 'spaceType': spaceType,
        if (storageRegion != null) 'storageRegion': storageRegion,
        if (temperature != null) 'temperature': temperature,
      };
}

/// The caller, with what they may do.
class MeDto {
  final bool isWorker;
  final List<String> permissions;
  final String tenant;
  final User user;

  const MeDto({
    required this.isWorker,
    required this.permissions,
    required this.tenant,
    required this.user,
  });

  factory MeDto.fromJson(Map<String, dynamic> json) => MeDto(
        isWorker: json['isWorker'] as bool,
        permissions: (json['permissions'] as List<dynamic>).map((e) => e as String).toList(),
        tenant: json['tenant'] as String,
        user: User.fromJson(json['user'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'isWorker': isWorker,
        'permissions': permissions,
        'tenant': tenant,
        'user': user.toJson(),
      };
}

class MobileShift {
  final bool active;
  final DateTime createdAt;
  final int createdBy;
  final DateTime endTime;
  final int id;
  final int shiftNumber;
  final DateTime startTime;
  final DateTime updatedAt;
  final int updatedBy;
  final int warehouseId;

  const MobileShift({
    required this.active,
    required this.createdAt,
    required this.createdBy,
    required this.endTime,
    required this.id,
    required this.shiftNumber,
    required this.startTime,
    required this.updatedAt,
    required this.updatedBy,
    required this.warehouseId,
  });

  factory MobileShift.fromJson(Map<String, dynamic> json) => MobileShift(
        active: json['active'] as bool,
        createdAt: DateTime.parse(json['createdAt'] as String),
        createdBy: (json['createdBy'] as num).toInt(),
        endTime: DateTime.parse(json['endTime'] as String),
        id: (json['id'] as num).toInt(),
        shiftNumber: (json['shiftNumber'] as num).toInt(),
        startTime: DateTime.parse(json['startTime'] as String),
        updatedAt: DateTime.parse(json['updatedAt'] as String),
        updatedBy: (json['updatedBy'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'active': active,
        'createdAt': createdAt.toUtc().toIso8601String(),
        'createdBy': createdBy,
        'endTime': endTime.toUtc().toIso8601String(),
        'id': id,
        'shiftNumber': shiftNumber,
        'startTime': startTime.toUtc().toIso8601String(),
        'updatedAt': updatedAt.toUtc().toIso8601String(),
        'updatedBy': updatedBy,
        'warehouseId': warehouseId,
      };
}

class MobileWorker {
  final int? allowedEarlyClockInMin;
  final DateTime? clockIn;
  final DateTime? clockOut;
  final int defaultWarehouseId;
  final String emailAddress;
  final String firstName;
  final String lastName;
  final int? nextOrCurrentShiftId;
  final String role;
  final DateTime? shiftEnd;
  final DateTime? shiftStart;
  final int userId;
  final String username;
  final int workerId;

  const MobileWorker({
    this.allowedEarlyClockInMin,
    this.clockIn,
    this.clockOut,
    required this.defaultWarehouseId,
    required this.emailAddress,
    required this.firstName,
    required this.lastName,
    this.nextOrCurrentShiftId,
    required this.role,
    this.shiftEnd,
    this.shiftStart,
    required this.userId,
    required this.username,
    required this.workerId,
  });

  factory MobileWorker.fromJson(Map<String, dynamic> json) => MobileWorker(
        allowedEarlyClockInMin: json['allowedEarlyClockInMin'] == null ? null : (json['allowedEarlyClockInMin'] as num).toInt(),
        clockIn: json['clockIn'] == null ? null : DateTime.parse(json['clockIn'] as String),
        clockOut: json['clockOut'] == null ? null : DateTime.parse(json['clockOut'] as String),
        defaultWarehouseId: (json['defaultWarehouseId'] as num).toInt(),
        emailAddress: json['emailAddress'] as String,
        firstName: json['firstName'] as String,
        lastName: json['lastName'] as String,
        nextOrCurrentShiftId: json['nextOrCurrentShiftId'] == null ? null : (json['nextOrCurrentShiftId'] as num).toInt(),
        role: json['role'] as String,
        shiftEnd: json['shiftEnd'] == null ? null : DateTime.parse(json['shiftEnd'] as String),
        shiftStart: json['shiftStart'] == null ? null : DateTime.parse(json['shiftStart'] as String),
        userId: (json['userId'] as num).toInt(),
        username: json['username'] as String,
        workerId: (json['workerId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (allowedEarlyClockInMin != null) 'allowedEarlyClockInMin': allowedEarlyClockInMin,
        if (clockIn != null) 'clockIn': clockIn?.toUtc().toIso8601String(),
        if (clockOut != null) 'clockOut': clockOut?.toUtc().toIso8601String(),
        'defaultWarehouseId': defaultWarehouseId,
        'emailAddress': emailAddress,
        'firstName': firstName,
        'lastName': lastName,
        if (nextOrCurrentShiftId != null) 'nextOrCurrentShiftId': nextOrCurrentShiftId,
        'role': role,
        if (shiftEnd != null) 'shiftEnd': shiftEnd?.toUtc().toIso8601String(),
        if (shiftStart != null) 'shiftStart': shiftStart?.toUtc().toIso8601String(),
        'userId': userId,
        'username': username,
        'workerId': workerId,
      };
}

/// A move done at once (`POST /inventory/moves`). Give exactly one of `lotId`, `palletId` or
/// `storageId` (everything stored in that location).
class MoveDto {
  final int? lotId;
  final String? note;
  final int? palletId;
  /// For a lot: how much (base units); the whole lot when left out. Part of a lot is split off.
  final int? qty;
  /// For serialized items (design.md §16.8): the serials moved, when part of a lot moves
  final List<String>? serials;
  /// Move everything stored in this location
  final int? storageId;
  /// For a lot: put it onto this pallet, already in the destination (else a new pallet, unless
  /// the lot moves whole and is alone on its pallet)
  final String? toPalletScanCode;
  /// Where it goes
  final String toStorageScanCode;

  const MoveDto({
    this.lotId,
    this.note,
    this.palletId,
    this.qty,
    this.serials,
    this.storageId,
    this.toPalletScanCode,
    required this.toStorageScanCode,
  });

  factory MoveDto.fromJson(Map<String, dynamic> json) => MoveDto(
        lotId: json['lotId'] == null ? null : (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        palletId: json['palletId'] == null ? null : (json['palletId'] as num).toInt(),
        qty: json['qty'] == null ? null : (json['qty'] as num).toInt(),
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        storageId: json['storageId'] == null ? null : (json['storageId'] as num).toInt(),
        toPalletScanCode: json['toPalletScanCode'] == null ? null : json['toPalletScanCode'] as String,
        toStorageScanCode: json['toStorageScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (lotId != null) 'lotId': lotId,
        if (note != null) 'note': note,
        if (palletId != null) 'palletId': palletId,
        if (qty != null) 'qty': qty,
        if (serials != null) 'serials': serials,
        if (storageId != null) 'storageId': storageId,
        if (toPalletScanCode != null) 'toPalletScanCode': toPalletScanCode,
        'toStorageScanCode': toStorageScanCode,
      };
}

/// The result of a move.
class MoveResult {
  /// The lots now in the destination (a split lot under its new id)
  final List<MovedLot> lots;
  final StorageLocation to;

  const MoveResult({
    required this.lots,
    required this.to,
  });

  factory MoveResult.fromJson(Map<String, dynamic> json) => MoveResult(
        lots: (json['lots'] as List<dynamic>).map((e) => MovedLot.fromJson(e as Map<String, dynamic>)).toList(),
        to: StorageLocation.fromJson(json['to'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'lots': lots.map((e) => e.toJson()).toList(),
        'to': to.toJson(),
      };
}

/// A MOVE or REPLENISH task.
class MoveTask {
  final int? assignedTo;
  final String? assignedToName;
  final DateTime? createdAt;
  final DateTime? finishedAt;
  final int? fromStorageId;
  final String? fromStorageName;
  final String? fromStorageScanCode;
  final int id;
  /// MOVE or REPLENISH
  final String kind;
  final int? lotId;
  final String? lotScanCode;
  final String? note;
  /// For a whole-pallet move
  final int? palletId;
  /// The pallet to take (the lot's, or the one moved whole)
  final String? palletScanCode;
  /// 1 (most urgent) to 5
  final int priority;
  /// Base units, for a lot (the whole lot when it was created without one)
  final int? qty;
  final int? refId;
  /// PICK_FACE (replenishment), KIT_WORK_ORDER or CROSS_DOCK (clearing a lane)
  final String? refType;
  final String? sku;
  /// OPEN, ASSIGNED, IN_PROGRESS, DONE or CANCELLED
  final String status;
  /// Where it goes; empty = wherever the worker scans
  final int? toStorageId;
  final String? toStorageName;
  final String? toStorageScanCode;
  final int warehouseId;

  const MoveTask({
    this.assignedTo,
    this.assignedToName,
    this.createdAt,
    this.finishedAt,
    this.fromStorageId,
    this.fromStorageName,
    this.fromStorageScanCode,
    required this.id,
    required this.kind,
    this.lotId,
    this.lotScanCode,
    this.note,
    this.palletId,
    this.palletScanCode,
    required this.priority,
    this.qty,
    this.refId,
    this.refType,
    this.sku,
    required this.status,
    this.toStorageId,
    this.toStorageName,
    this.toStorageScanCode,
    required this.warehouseId,
  });

  factory MoveTask.fromJson(Map<String, dynamic> json) => MoveTask(
        assignedTo: json['assignedTo'] == null ? null : (json['assignedTo'] as num).toInt(),
        assignedToName: json['assignedToName'] == null ? null : json['assignedToName'] as String,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        finishedAt: json['finishedAt'] == null ? null : DateTime.parse(json['finishedAt'] as String),
        fromStorageId: json['fromStorageId'] == null ? null : (json['fromStorageId'] as num).toInt(),
        fromStorageName: json['fromStorageName'] == null ? null : json['fromStorageName'] as String,
        fromStorageScanCode: json['fromStorageScanCode'] == null ? null : json['fromStorageScanCode'] as String,
        id: (json['id'] as num).toInt(),
        kind: json['kind'] as String,
        lotId: json['lotId'] == null ? null : (json['lotId'] as num).toInt(),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        note: json['note'] == null ? null : json['note'] as String,
        palletId: json['palletId'] == null ? null : (json['palletId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        priority: (json['priority'] as num).toInt(),
        qty: json['qty'] == null ? null : (json['qty'] as num).toInt(),
        refId: json['refId'] == null ? null : (json['refId'] as num).toInt(),
        refType: json['refType'] == null ? null : json['refType'] as String,
        sku: json['sku'] == null ? null : json['sku'] as String,
        status: json['status'] as String,
        toStorageId: json['toStorageId'] == null ? null : (json['toStorageId'] as num).toInt(),
        toStorageName: json['toStorageName'] == null ? null : json['toStorageName'] as String,
        toStorageScanCode: json['toStorageScanCode'] == null ? null : json['toStorageScanCode'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (assignedTo != null) 'assignedTo': assignedTo,
        if (assignedToName != null) 'assignedToName': assignedToName,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (finishedAt != null) 'finishedAt': finishedAt?.toUtc().toIso8601String(),
        if (fromStorageId != null) 'fromStorageId': fromStorageId,
        if (fromStorageName != null) 'fromStorageName': fromStorageName,
        if (fromStorageScanCode != null) 'fromStorageScanCode': fromStorageScanCode,
        'id': id,
        'kind': kind,
        if (lotId != null) 'lotId': lotId,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        if (note != null) 'note': note,
        if (palletId != null) 'palletId': palletId,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'priority': priority,
        if (qty != null) 'qty': qty,
        if (refId != null) 'refId': refId,
        if (refType != null) 'refType': refType,
        if (sku != null) 'sku': sku,
        'status': status,
        if (toStorageId != null) 'toStorageId': toStorageId,
        if (toStorageName != null) 'toStorageName': toStorageName,
        if (toStorageScanCode != null) 'toStorageScanCode': toStorageScanCode,
        'warehouseId': warehouseId,
      };
}

/// A move task to create (`POST /tasks/moves`). Give `lotId` or `palletId`.
class MoveTaskDto {
  final int? lotId;
  final String? note;
  final int? palletId;
  /// 1 (most urgent) to 5; 3 when left out
  final int? priority;
  /// For a lot, base units (the whole lot when left out)
  final int? qty;
  /// Where it goes; left out, the worker chooses
  final int? toStorageId;

  const MoveTaskDto({
    this.lotId,
    this.note,
    this.palletId,
    this.priority,
    this.qty,
    this.toStorageId,
  });

  factory MoveTaskDto.fromJson(Map<String, dynamic> json) => MoveTaskDto(
        lotId: json['lotId'] == null ? null : (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        palletId: json['palletId'] == null ? null : (json['palletId'] as num).toInt(),
        priority: json['priority'] == null ? null : (json['priority'] as num).toInt(),
        qty: json['qty'] == null ? null : (json['qty'] as num).toInt(),
        toStorageId: json['toStorageId'] == null ? null : (json['toStorageId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (lotId != null) 'lotId': lotId,
        if (note != null) 'note': note,
        if (palletId != null) 'palletId': palletId,
        if (priority != null) 'priority': priority,
        if (qty != null) 'qty': qty,
        if (toStorageId != null) 'toStorageId': toStorageId,
      };
}

/// A lot after a move.
class MovedLot {
  final int lotId;
  final int palletId;
  final String? palletScanCode;
  final int qty;
  final String sku;

  const MovedLot({
    required this.lotId,
    required this.palletId,
    this.palletScanCode,
    required this.qty,
    required this.sku,
  });

  factory MovedLot.fromJson(Map<String, dynamic> json) => MovedLot(
        lotId: (json['lotId'] as num).toInt(),
        palletId: (json['palletId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'lotId': lotId,
        'palletId': palletId,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'qty': qty,
        'sku': sku,
      };
}

/// "My day" on the handheld: today's numbers, the activity going on and the tasks finished.
class MyDay {
  final IndirectActivity? activity;
  final DateTime? clockedInAt;
  /// The latest first, at most 50
  final List<FinishedTask> finished;
  final PerformanceRow today;

  const MyDay({
    this.activity,
    this.clockedInAt,
    required this.finished,
    required this.today,
  });

  factory MyDay.fromJson(Map<String, dynamic> json) => MyDay(
        activity: json['activity'] == null ? null : IndirectActivity.fromJson(json['activity'] as Map<String, dynamic>),
        clockedInAt: json['clockedInAt'] == null ? null : DateTime.parse(json['clockedInAt'] as String),
        finished: (json['finished'] as List<dynamic>).map((e) => FinishedTask.fromJson(e as Map<String, dynamic>)).toList(),
        today: PerformanceRow.fromJson(json['today'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        if (activity != null) 'activity': activity?.toJson(),
        if (clockedInAt != null) 'clockedInAt': clockedInAt?.toUtc().toIso8601String(),
        'finished': finished.map((e) => e.toJson()).toList(),
        'today': today.toJson(),
      };
}

class NestDto {
  final String parentLpn;

  const NestDto({
    required this.parentLpn,
  });

  factory NestDto.fromJson(Map<String, dynamic> json) => NestDto(
        parentLpn: json['parentLpn'] as String,
      );

  Map<String, dynamic> toJson() => {
        'parentLpn': parentLpn,
      };
}

/// Creating containers: `count` new LPNs, optionally inside a pallet.
class NewContainersDto {
  /// PALLET, CASE, TOTE or CARTON
  final String containerType;
  /// 1 to 100; 1 when left out
  final int? count;
  /// Put them in this pallet
  final String? parentLpn;
  final int warehouseId;

  const NewContainersDto({
    required this.containerType,
    this.count,
    this.parentLpn,
    required this.warehouseId,
  });

  factory NewContainersDto.fromJson(Map<String, dynamic> json) => NewContainersDto(
        containerType: json['containerType'] as String,
        count: json['count'] == null ? null : (json['count'] as num).toInt(),
        parentLpn: json['parentLpn'] == null ? null : json['parentLpn'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'containerType': containerType,
        if (count != null) 'count': count,
        if (parentLpn != null) 'parentLpn': parentLpn,
        'warehouseId': warehouseId,
      };
}

/// Opens a draft: a copy of the published version, or of the version named.
class NewDraftDto {
  final int? fromVersionId;

  const NewDraftDto({
    this.fromVersionId,
  });

  factory NewDraftDto.fromJson(Map<String, dynamic> json) => NewDraftDto(
        fromVersionId: json['fromVersionId'] == null ? null : (json['fromVersionId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (fromVersionId != null) 'fromVersionId': fromVersionId,
      };
}

class NewTenantDto {
  /// The tenant's first admin, who gets an invitation to set a password
  final String adminEmail;
  /// 1-32 lowercase letters, digits or dashes; what users type as their organization
  final String code;
  /// A SQLite URL; empty: a new file `<code>.db` in TENANT_DATA_DIR
  final String? databaseUrl;
  final String name;

  const NewTenantDto({
    required this.adminEmail,
    required this.code,
    this.databaseUrl,
    required this.name,
  });

  factory NewTenantDto.fromJson(Map<String, dynamic> json) => NewTenantDto(
        adminEmail: json['adminEmail'] as String,
        code: json['code'] as String,
        databaseUrl: json['databaseUrl'] == null ? null : json['databaseUrl'] as String,
        name: json['name'] as String,
      );

  Map<String, dynamic> toJson() => {
        'adminEmail': adminEmail,
        'code': code,
        if (databaseUrl != null) 'databaseUrl': databaseUrl,
        'name': name,
      };
}

/// A new user (`POST /api/users`).
class NewUserDto {
  final String emailAddress;
  final String firstName;
  final String lastName;
  final String password;
  final String role;
  final String username;

  const NewUserDto({
    required this.emailAddress,
    required this.firstName,
    required this.lastName,
    required this.password,
    required this.role,
    required this.username,
  });

  factory NewUserDto.fromJson(Map<String, dynamic> json) => NewUserDto(
        emailAddress: json['emailAddress'] as String,
        firstName: json['firstName'] as String,
        lastName: json['lastName'] as String,
        password: json['password'] as String,
        role: json['role'] as String,
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        'emailAddress': emailAddress,
        'firstName': firstName,
        'lastName': lastName,
        'password': password,
        'role': role,
        'username': username,
      };
}

/// An entry in the in-app feed.
class Notification {
  final int code;
  final DateTime? createdAt;
  final int exceptionId;
  final int id;
  final int level;
  final String message;
  final DateTime? readAt;
  final int warehouseId;

  const Notification({
    required this.code,
    this.createdAt,
    required this.exceptionId,
    required this.id,
    required this.level,
    required this.message,
    this.readAt,
    required this.warehouseId,
  });

  factory Notification.fromJson(Map<String, dynamic> json) => Notification(
        code: (json['code'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        exceptionId: (json['exceptionId'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        level: (json['level'] as num).toInt(),
        message: json['message'] as String,
        readAt: json['readAt'] == null ? null : DateTime.parse(json['readAt'] as String),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'code': code,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        'exceptionId': exceptionId,
        'id': id,
        'level': level,
        'message': message,
        if (readAt != null) 'readAt': readAt?.toUtc().toIso8601String(),
        'warehouseId': warehouseId,
      };
}

/// The feed: the latest entries and how many are unread.
class NotificationFeed {
  final List<Notification> items;
  final int unread;

  const NotificationFeed({
    required this.items,
    required this.unread,
  });

  factory NotificationFeed.fromJson(Map<String, dynamic> json) => NotificationFeed(
        items: (json['items'] as List<dynamic>).map((e) => Notification.fromJson(e as Map<String, dynamic>)).toList(),
        unread: (json['unread'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'items': items.map((e) => e.toJson()).toList(),
        'unread': unread,
      };
}

/// A layout object's locations rolled up: a ratio for occupancy and replenishment, the lowest
/// for expiry, otherwise the sum.
class ObjectOverlay {
  final String label;
  /// The worst level among its locations (for OCCUPANCY, from the object's overall percentage)
  final String level;
  /// How many of its locations have a value
  final int locations;
  final String objectKey;
  final double value;

  const ObjectOverlay({
    required this.label,
    required this.level,
    required this.locations,
    required this.objectKey,
    required this.value,
  });

  factory ObjectOverlay.fromJson(Map<String, dynamic> json) => ObjectOverlay(
        label: json['label'] as String,
        level: json['level'] as String,
        locations: (json['locations'] as num).toInt(),
        objectKey: json['objectKey'] as String,
        value: (json['value'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'label': label,
        'level': level,
        'locations': locations,
        'objectKey': objectKey,
        'value': value,
      };
}

class OnTimeReport {
  final String from;
  /// carrier, vendor or week
  final String groupBy;
  final List<OnTimeRow> rows;
  final String to;
  final OnTimeRow total;

  const OnTimeReport({
    required this.from,
    required this.groupBy,
    required this.rows,
    required this.to,
    required this.total,
  });

  factory OnTimeReport.fromJson(Map<String, dynamic> json) => OnTimeReport(
        from: json['from'] as String,
        groupBy: json['groupBy'] as String,
        rows: (json['rows'] as List<dynamic>).map((e) => OnTimeRow.fromJson(e as Map<String, dynamic>)).toList(),
        to: json['to'] as String,
        total: OnTimeRow.fromJson(json['total'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'from': from,
        'groupBy': groupBy,
        'rows': rows.map((e) => e.toJson()).toList(),
        'to': to,
        'total': total.toJson(),
      };
}

class OnTimeRow {
  final int appointments;
  final int early;
  final String key;
  final String label;
  final int late;
  final int noShow;
  final int onTime;
  /// Early or on time, of those that came or didn't (cancelled left out), percent
  final double? onTimePct;

  const OnTimeRow({
    required this.appointments,
    required this.early,
    required this.key,
    required this.label,
    required this.late,
    required this.noShow,
    required this.onTime,
    this.onTimePct,
  });

  factory OnTimeRow.fromJson(Map<String, dynamic> json) => OnTimeRow(
        appointments: (json['appointments'] as num).toInt(),
        early: (json['early'] as num).toInt(),
        key: json['key'] as String,
        label: json['label'] as String,
        late: (json['late'] as num).toInt(),
        noShow: (json['noShow'] as num).toInt(),
        onTime: (json['onTime'] as num).toInt(),
        onTimePct: json['onTimePct'] == null ? null : (json['onTimePct'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'appointments': appointments,
        'early': early,
        'key': key,
        'label': label,
        'late': late,
        'noShow': noShow,
        'onTime': onTime,
        if (onTimePct != null) 'onTimePct': onTimePct,
      };
}

class OpenCartonDto {
  /// Absent: a carton of no standard type (enter its size when closing)
  final int? cartonTypeId;
  final int orderId;

  const OpenCartonDto({
    this.cartonTypeId,
    required this.orderId,
  });

  factory OpenCartonDto.fromJson(Map<String, dynamic> json) => OpenCartonDto(
        cartonTypeId: json['cartonTypeId'] == null ? null : (json['cartonTypeId'] as num).toInt(),
        orderId: (json['orderId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (cartonTypeId != null) 'cartonTypeId': cartonTypeId,
        'orderId': orderId,
      };
}

/// A receiving load at a dock, with its pallets still to receive.
class OpenLoad {
  final String? dockName;
  final int loadId;
  final List<OpenPallet> pallets;
  final String? referenceNumber;
  final String status;

  const OpenLoad({
    this.dockName,
    required this.loadId,
    required this.pallets,
    this.referenceNumber,
    required this.status,
  });

  factory OpenLoad.fromJson(Map<String, dynamic> json) => OpenLoad(
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        loadId: (json['loadId'] as num).toInt(),
        pallets: (json['pallets'] as List<dynamic>).map((e) => OpenPallet.fromJson(e as Map<String, dynamic>)).toList(),
        referenceNumber: json['referenceNumber'] == null ? null : json['referenceNumber'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (dockName != null) 'dockName': dockName,
        'loadId': loadId,
        'pallets': pallets.map((e) => e.toJson()).toList(),
        if (referenceNumber != null) 'referenceNumber': referenceNumber,
        'status': status,
      };
}

/// A pallet still to receive, for labelling.
class OpenPallet {
  /// E.g. "10 × 1000-1000-01, 5 × 2000-2000-02"
  final String contents;
  final int loadId;
  final int palletId;
  /// Its code now (may be blank or a vendor's code that won't scan)
  final String? scanCode;
  final int units;

  const OpenPallet({
    required this.contents,
    required this.loadId,
    required this.palletId,
    this.scanCode,
    required this.units,
  });

  factory OpenPallet.fromJson(Map<String, dynamic> json) => OpenPallet(
        contents: json['contents'] as String,
        loadId: (json['loadId'] as num).toInt(),
        palletId: (json['palletId'] as num).toInt(),
        scanCode: json['scanCode'] == null ? null : json['scanCode'] as String,
        units: (json['units'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'contents': contents,
        'loadId': loadId,
        'palletId': palletId,
        if (scanCode != null) 'scanCode': scanCode,
        'units': units,
      };
}

class Order {
  final int? carrierCompanyId;
  /// The carrier's name, for display
  final String? carrierName;
  final DateTime? createdAt;
  final int? customerCompanyId;
  /// The customer's name, for display
  final String? customerName;
  final String? customerPo;
  final String? deliveryInstructions;
  final String? holdReason;
  final int id;
  final String? notes;
  final String orderNumber;
  /// 1 (most urgent) to 5
  final int priority;
  final int qtyAllocated;
  /// Sum over the lines, in base units
  final int qtyOrdered;
  /// In closed or loaded cartons
  final int qtyPacked;
  final int qtyPicked;
  final int qtyPlanned;
  final int qtyShipped;
  final DateTime? requestedDeliveryDate;
  final DateTime? requestedShipDate;
  final String? serviceLevel;
  /// LTL, FTL, PARCEL or PICKUP
  final String? shipMethod;
  final String? shipToAddress1;
  final String? shipToAddress2;
  final String? shipToCity;
  final String? shipToCountry;
  final String? shipToEmail;
  final String? shipToName;
  final String? shipToPhone;
  final String? shipToPostalCode;
  final String? shipToState;
  /// NEW, ALLOCATED, PICKING, PICKED, PARTIALLY_SHIPPED, SHIPPED, ON_HOLD or CANCELLED
  final String status;
  final DateTime? updatedAt;
  final int warehouseId;

  const Order({
    this.carrierCompanyId,
    this.carrierName,
    this.createdAt,
    this.customerCompanyId,
    this.customerName,
    this.customerPo,
    this.deliveryInstructions,
    this.holdReason,
    required this.id,
    this.notes,
    required this.orderNumber,
    required this.priority,
    required this.qtyAllocated,
    required this.qtyOrdered,
    required this.qtyPacked,
    required this.qtyPicked,
    required this.qtyPlanned,
    required this.qtyShipped,
    this.requestedDeliveryDate,
    this.requestedShipDate,
    this.serviceLevel,
    this.shipMethod,
    this.shipToAddress1,
    this.shipToAddress2,
    this.shipToCity,
    this.shipToCountry,
    this.shipToEmail,
    this.shipToName,
    this.shipToPhone,
    this.shipToPostalCode,
    this.shipToState,
    required this.status,
    this.updatedAt,
    required this.warehouseId,
  });

  factory Order.fromJson(Map<String, dynamic> json) => Order(
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        customerCompanyId: json['customerCompanyId'] == null ? null : (json['customerCompanyId'] as num).toInt(),
        customerName: json['customerName'] == null ? null : json['customerName'] as String,
        customerPo: json['customerPo'] == null ? null : json['customerPo'] as String,
        deliveryInstructions: json['deliveryInstructions'] == null ? null : json['deliveryInstructions'] as String,
        holdReason: json['holdReason'] == null ? null : json['holdReason'] as String,
        id: (json['id'] as num).toInt(),
        notes: json['notes'] == null ? null : json['notes'] as String,
        orderNumber: json['orderNumber'] as String,
        priority: (json['priority'] as num).toInt(),
        qtyAllocated: (json['qtyAllocated'] as num).toInt(),
        qtyOrdered: (json['qtyOrdered'] as num).toInt(),
        qtyPacked: (json['qtyPacked'] as num).toInt(),
        qtyPicked: (json['qtyPicked'] as num).toInt(),
        qtyPlanned: (json['qtyPlanned'] as num).toInt(),
        qtyShipped: (json['qtyShipped'] as num).toInt(),
        requestedDeliveryDate: json['requestedDeliveryDate'] == null ? null : DateTime.parse(json['requestedDeliveryDate'] as String),
        requestedShipDate: json['requestedShipDate'] == null ? null : DateTime.parse(json['requestedShipDate'] as String),
        serviceLevel: json['serviceLevel'] == null ? null : json['serviceLevel'] as String,
        shipMethod: json['shipMethod'] == null ? null : json['shipMethod'] as String,
        shipToAddress1: json['shipToAddress1'] == null ? null : json['shipToAddress1'] as String,
        shipToAddress2: json['shipToAddress2'] == null ? null : json['shipToAddress2'] as String,
        shipToCity: json['shipToCity'] == null ? null : json['shipToCity'] as String,
        shipToCountry: json['shipToCountry'] == null ? null : json['shipToCountry'] as String,
        shipToEmail: json['shipToEmail'] == null ? null : json['shipToEmail'] as String,
        shipToName: json['shipToName'] == null ? null : json['shipToName'] as String,
        shipToPhone: json['shipToPhone'] == null ? null : json['shipToPhone'] as String,
        shipToPostalCode: json['shipToPostalCode'] == null ? null : json['shipToPostalCode'] as String,
        shipToState: json['shipToState'] == null ? null : json['shipToState'] as String,
        status: json['status'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (carrierName != null) 'carrierName': carrierName,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (customerCompanyId != null) 'customerCompanyId': customerCompanyId,
        if (customerName != null) 'customerName': customerName,
        if (customerPo != null) 'customerPo': customerPo,
        if (deliveryInstructions != null) 'deliveryInstructions': deliveryInstructions,
        if (holdReason != null) 'holdReason': holdReason,
        'id': id,
        if (notes != null) 'notes': notes,
        'orderNumber': orderNumber,
        'priority': priority,
        'qtyAllocated': qtyAllocated,
        'qtyOrdered': qtyOrdered,
        'qtyPacked': qtyPacked,
        'qtyPicked': qtyPicked,
        'qtyPlanned': qtyPlanned,
        'qtyShipped': qtyShipped,
        if (requestedDeliveryDate != null) 'requestedDeliveryDate': requestedDeliveryDate?.toUtc().toIso8601String(),
        if (requestedShipDate != null) 'requestedShipDate': requestedShipDate?.toUtc().toIso8601String(),
        if (serviceLevel != null) 'serviceLevel': serviceLevel,
        if (shipMethod != null) 'shipMethod': shipMethod,
        if (shipToAddress1 != null) 'shipToAddress1': shipToAddress1,
        if (shipToAddress2 != null) 'shipToAddress2': shipToAddress2,
        if (shipToCity != null) 'shipToCity': shipToCity,
        if (shipToCountry != null) 'shipToCountry': shipToCountry,
        if (shipToEmail != null) 'shipToEmail': shipToEmail,
        if (shipToName != null) 'shipToName': shipToName,
        if (shipToPhone != null) 'shipToPhone': shipToPhone,
        if (shipToPostalCode != null) 'shipToPostalCode': shipToPostalCode,
        if (shipToState != null) 'shipToState': shipToState,
        'status': status,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        'warehouseId': warehouseId,
      };
}

/// Hold, release or cancel an order.
class OrderActionDto {
  /// HOLD, RELEASE or CANCEL
  final String action;
  /// Why (kept with a hold)
  final String? reason;

  const OrderActionDto({
    required this.action,
    this.reason,
  });

  factory OrderActionDto.fromJson(Map<String, dynamic> json) => OrderActionDto(
        action: json['action'] as String,
        reason: json['reason'] == null ? null : json['reason'] as String,
      );

  Map<String, dynamic> toJson() => {
        'action': action,
        if (reason != null) 'reason': reason,
      };
}

class OrderDetail {
  final List<OrderLine> lines;
  final List<OrderLoad> loads;
  final Order order;

  const OrderDetail({
    required this.lines,
    required this.loads,
    required this.order,
  });

  factory OrderDetail.fromJson(Map<String, dynamic> json) => OrderDetail(
        lines: (json['lines'] as List<dynamic>).map((e) => OrderLine.fromJson(e as Map<String, dynamic>)).toList(),
        loads: (json['loads'] as List<dynamic>).map((e) => OrderLoad.fromJson(e as Map<String, dynamic>)).toList(),
        order: Order.fromJson(json['order'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'lines': lines.map((e) => e.toJson()).toList(),
        'loads': loads.map((e) => e.toJson()).toList(),
        'order': order.toJson(),
      };
}

/// A new order, or the full new state of one being edited.
class OrderDto {
  /// A company that is a carrier
  final int? carrierCompanyId;
  /// A company that is a customer
  final int? customerCompanyId;
  final String? customerPo;
  /// For the carrier, printed on the bill of lading (design.md §17.7)
  final String? deliveryInstructions;
  final List<OrderLineDto> lines;
  final String? notes;
  /// Unique per warehouse; sending the same number again is a 409, so an ERP can resend safely
  final String orderNumber;
  /// 1 (most urgent) to 5; default 3
  final int? priority;
  final DateTime? requestedDeliveryDate;
  final DateTime? requestedShipDate;
  final String? serviceLevel;
  /// LTL, FTL, PARCEL or PICKUP
  final String? shipMethod;
  final String? shipToAddress1;
  final String? shipToAddress2;
  final String? shipToCity;
  final String? shipToCountry;
  final String? shipToEmail;
  final String? shipToName;
  final String? shipToPhone;
  final String? shipToPostalCode;
  final String? shipToState;
  final int warehouseId;

  const OrderDto({
    this.carrierCompanyId,
    this.customerCompanyId,
    this.customerPo,
    this.deliveryInstructions,
    required this.lines,
    this.notes,
    required this.orderNumber,
    this.priority,
    this.requestedDeliveryDate,
    this.requestedShipDate,
    this.serviceLevel,
    this.shipMethod,
    this.shipToAddress1,
    this.shipToAddress2,
    this.shipToCity,
    this.shipToCountry,
    this.shipToEmail,
    this.shipToName,
    this.shipToPhone,
    this.shipToPostalCode,
    this.shipToState,
    required this.warehouseId,
  });

  factory OrderDto.fromJson(Map<String, dynamic> json) => OrderDto(
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        customerCompanyId: json['customerCompanyId'] == null ? null : (json['customerCompanyId'] as num).toInt(),
        customerPo: json['customerPo'] == null ? null : json['customerPo'] as String,
        deliveryInstructions: json['deliveryInstructions'] == null ? null : json['deliveryInstructions'] as String,
        lines: (json['lines'] as List<dynamic>).map((e) => OrderLineDto.fromJson(e as Map<String, dynamic>)).toList(),
        notes: json['notes'] == null ? null : json['notes'] as String,
        orderNumber: json['orderNumber'] as String,
        priority: json['priority'] == null ? null : (json['priority'] as num).toInt(),
        requestedDeliveryDate: json['requestedDeliveryDate'] == null ? null : DateTime.parse(json['requestedDeliveryDate'] as String),
        requestedShipDate: json['requestedShipDate'] == null ? null : DateTime.parse(json['requestedShipDate'] as String),
        serviceLevel: json['serviceLevel'] == null ? null : json['serviceLevel'] as String,
        shipMethod: json['shipMethod'] == null ? null : json['shipMethod'] as String,
        shipToAddress1: json['shipToAddress1'] == null ? null : json['shipToAddress1'] as String,
        shipToAddress2: json['shipToAddress2'] == null ? null : json['shipToAddress2'] as String,
        shipToCity: json['shipToCity'] == null ? null : json['shipToCity'] as String,
        shipToCountry: json['shipToCountry'] == null ? null : json['shipToCountry'] as String,
        shipToEmail: json['shipToEmail'] == null ? null : json['shipToEmail'] as String,
        shipToName: json['shipToName'] == null ? null : json['shipToName'] as String,
        shipToPhone: json['shipToPhone'] == null ? null : json['shipToPhone'] as String,
        shipToPostalCode: json['shipToPostalCode'] == null ? null : json['shipToPostalCode'] as String,
        shipToState: json['shipToState'] == null ? null : json['shipToState'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (customerCompanyId != null) 'customerCompanyId': customerCompanyId,
        if (customerPo != null) 'customerPo': customerPo,
        if (deliveryInstructions != null) 'deliveryInstructions': deliveryInstructions,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (notes != null) 'notes': notes,
        'orderNumber': orderNumber,
        if (priority != null) 'priority': priority,
        if (requestedDeliveryDate != null) 'requestedDeliveryDate': requestedDeliveryDate?.toUtc().toIso8601String(),
        if (requestedShipDate != null) 'requestedShipDate': requestedShipDate?.toUtc().toIso8601String(),
        if (serviceLevel != null) 'serviceLevel': serviceLevel,
        if (shipMethod != null) 'shipMethod': shipMethod,
        if (shipToAddress1 != null) 'shipToAddress1': shipToAddress1,
        if (shipToAddress2 != null) 'shipToAddress2': shipToAddress2,
        if (shipToCity != null) 'shipToCity': shipToCity,
        if (shipToCountry != null) 'shipToCountry': shipToCountry,
        if (shipToEmail != null) 'shipToEmail': shipToEmail,
        if (shipToName != null) 'shipToName': shipToName,
        if (shipToPhone != null) 'shipToPhone': shipToPhone,
        if (shipToPostalCode != null) 'shipToPostalCode': shipToPostalCode,
        if (shipToState != null) 'shipToState': shipToState,
        'warehouseId': warehouseId,
      };
}

class OrderLine {
  final int id;
  final int lineNumber;
  /// Only this lot (scan code) may be picked
  final String? lotScanCode;
  /// Only lots with at least this many days before their best-by date may be picked
  final int? minDaysToExpiry;
  /// The item's name
  final String? name;
  final int orderId;
  /// In pending or picked picks
  final int qtyAllocated;
  /// The ordered quantity in the item's units, e.g. "2 PL + 6 CS"
  final String? qtyDisplay;
  /// In the item's base unit
  final int qtyOrdered;
  /// In closed or loaded cartons (design.md §17.4)
  final int qtyPacked;
  final int qtyPicked;
  /// On open or completed shipping loads (a completed load counts what it shipped)
  final int qtyPlanned;
  /// Picked onto loads that have completed
  final int qtyShipped;
  final String sku;

  const OrderLine({
    required this.id,
    required this.lineNumber,
    this.lotScanCode,
    this.minDaysToExpiry,
    this.name,
    required this.orderId,
    required this.qtyAllocated,
    this.qtyDisplay,
    required this.qtyOrdered,
    required this.qtyPacked,
    required this.qtyPicked,
    required this.qtyPlanned,
    required this.qtyShipped,
    required this.sku,
  });

  factory OrderLine.fromJson(Map<String, dynamic> json) => OrderLine(
        id: (json['id'] as num).toInt(),
        lineNumber: (json['lineNumber'] as num).toInt(),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        minDaysToExpiry: json['minDaysToExpiry'] == null ? null : (json['minDaysToExpiry'] as num).toInt(),
        name: json['name'] == null ? null : json['name'] as String,
        orderId: (json['orderId'] as num).toInt(),
        qtyAllocated: (json['qtyAllocated'] as num).toInt(),
        qtyDisplay: json['qtyDisplay'] == null ? null : json['qtyDisplay'] as String,
        qtyOrdered: (json['qtyOrdered'] as num).toInt(),
        qtyPacked: (json['qtyPacked'] as num).toInt(),
        qtyPicked: (json['qtyPicked'] as num).toInt(),
        qtyPlanned: (json['qtyPlanned'] as num).toInt(),
        qtyShipped: (json['qtyShipped'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        'lineNumber': lineNumber,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        if (minDaysToExpiry != null) 'minDaysToExpiry': minDaysToExpiry,
        if (name != null) 'name': name,
        'orderId': orderId,
        'qtyAllocated': qtyAllocated,
        if (qtyDisplay != null) 'qtyDisplay': qtyDisplay,
        'qtyOrdered': qtyOrdered,
        'qtyPacked': qtyPacked,
        'qtyPicked': qtyPicked,
        'qtyPlanned': qtyPlanned,
        'qtyShipped': qtyShipped,
        'sku': sku,
      };
}

class OrderLineDto {
  /// A GTIN instead of the SKU (gives the item and the unit)
  final String? gtin;
  final String? lotScanCode;
  final int? minDaysToExpiry;
  /// In `uom`, or the item's base unit
  final int qty;
  /// May be left empty when `gtin` is given
  final String? sku;
  /// A unit of the item (e.g. CS); absent means the base unit
  final String? uom;

  const OrderLineDto({
    this.gtin,
    this.lotScanCode,
    this.minDaysToExpiry,
    required this.qty,
    this.sku,
    this.uom,
  });

  factory OrderLineDto.fromJson(Map<String, dynamic> json) => OrderLineDto(
        gtin: json['gtin'] == null ? null : json['gtin'] as String,
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        minDaysToExpiry: json['minDaysToExpiry'] == null ? null : (json['minDaysToExpiry'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] == null ? null : json['sku'] as String,
        uom: json['uom'] == null ? null : json['uom'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (gtin != null) 'gtin': gtin,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        if (minDaysToExpiry != null) 'minDaysToExpiry': minDaysToExpiry,
        'qty': qty,
        if (sku != null) 'sku': sku,
        if (uom != null) 'uom': uom,
      };
}

/// A load an order is planned onto.
class OrderLoad {
  final DateTime expectedDelivery;
  final int loadId;
  /// How much of the order is planned onto this load
  final int qty;
  final String referenceNumber;
  final String status;

  const OrderLoad({
    required this.expectedDelivery,
    required this.loadId,
    required this.qty,
    required this.referenceNumber,
    required this.status,
  });

  factory OrderLoad.fromJson(Map<String, dynamic> json) => OrderLoad(
        expectedDelivery: DateTime.parse(json['expectedDelivery'] as String),
        loadId: (json['loadId'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        referenceNumber: json['referenceNumber'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        'expectedDelivery': expectedDelivery.toUtc().toIso8601String(),
        'loadId': loadId,
        'qty': qty,
        'referenceNumber': referenceNumber,
        'status': status,
      };
}

/// A queued webhook delivery.
class OutboxEntry {
  final int attempts;
  final DateTime? createdAt;
  final String event;
  final int id;
  final String? lastError;
  final String? nextAttemptAt;
  /// PENDING, SENT or DEAD
  final String status;
  final int webhookId;
  final String webhookName;

  const OutboxEntry({
    required this.attempts,
    this.createdAt,
    required this.event,
    required this.id,
    this.lastError,
    this.nextAttemptAt,
    required this.status,
    required this.webhookId,
    required this.webhookName,
  });

  factory OutboxEntry.fromJson(Map<String, dynamic> json) => OutboxEntry(
        attempts: (json['attempts'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        event: json['event'] as String,
        id: (json['id'] as num).toInt(),
        lastError: json['lastError'] == null ? null : json['lastError'] as String,
        nextAttemptAt: json['nextAttemptAt'] == null ? null : json['nextAttemptAt'] as String,
        status: json['status'] as String,
        webhookId: (json['webhookId'] as num).toInt(),
        webhookName: json['webhookName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'attempts': attempts,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        'event': event,
        'id': id,
        if (lastError != null) 'lastError': lastError,
        if (nextAttemptAt != null) 'nextAttemptAt': nextAttemptAt,
        'status': status,
        'webhookId': webhookId,
        'webhookName': webhookName,
      };
}

/// One overlay for a warehouse.
class Overlay {
  final String generatedAt;
  final String kind;
  /// Locations with something to show (every location with a capacity, for OCCUPANCY)
  final List<LocationOverlay> locations;
  /// The largest location value, to scale a heat map
  final double max;
  final List<ObjectOverlay> objects;
  final String? period;
  /// What `value` counts: "%", "days", "picks", "items", "lots" or "currency"
  final String unit;

  const Overlay({
    required this.generatedAt,
    required this.kind,
    required this.locations,
    required this.max,
    required this.objects,
    this.period,
    required this.unit,
  });

  factory Overlay.fromJson(Map<String, dynamic> json) => Overlay(
        generatedAt: json['generatedAt'] as String,
        kind: json['kind'] as String,
        locations: (json['locations'] as List<dynamic>).map((e) => LocationOverlay.fromJson(e as Map<String, dynamic>)).toList(),
        max: (json['max'] as num).toDouble(),
        objects: (json['objects'] as List<dynamic>).map((e) => ObjectOverlay.fromJson(e as Map<String, dynamic>)).toList(),
        period: json['period'] == null ? null : json['period'] as String,
        unit: json['unit'] as String,
      );

  Map<String, dynamic> toJson() => {
        'generatedAt': generatedAt,
        'kind': kind,
        'locations': locations.map((e) => e.toJson()).toList(),
        'max': max,
        'objects': objects.map((e) => e.toJson()).toList(),
        if (period != null) 'period': period,
        'unit': unit,
      };
}

class PackItemDto {
  /// How many of what was scanned; default 1
  final int? qty;
  /// The SKU, a GTIN of the item (its units count) or a lot code
  final String scan;

  const PackItemDto({
    this.qty,
    required this.scan,
  });

  factory PackItemDto.fromJson(Map<String, dynamic> json) => PackItemDto(
        qty: json['qty'] == null ? null : (json['qty'] as num).toInt(),
        scan: json['scan'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (qty != null) 'qty': qty,
        'scan': scan,
      };
}

/// An order line's picked stock and how much of it is packed.
class PackLine {
  final int lineNumber;
  final String? name;
  final int orderLineId;
  final int qtyOrdered;
  /// In cartons (open or closed)
  final int qtyPacked;
  /// Picked, on loads not shipped or cancelled
  final int qtyPicked;
  final int qtyToPack;
  final String sku;

  const PackLine({
    required this.lineNumber,
    this.name,
    required this.orderLineId,
    required this.qtyOrdered,
    required this.qtyPacked,
    required this.qtyPicked,
    required this.qtyToPack,
    required this.sku,
  });

  factory PackLine.fromJson(Map<String, dynamic> json) => PackLine(
        lineNumber: (json['lineNumber'] as num).toInt(),
        name: json['name'] == null ? null : json['name'] as String,
        orderLineId: (json['orderLineId'] as num).toInt(),
        qtyOrdered: (json['qtyOrdered'] as num).toInt(),
        qtyPacked: (json['qtyPacked'] as num).toInt(),
        qtyPicked: (json['qtyPicked'] as num).toInt(),
        qtyToPack: (json['qtyToPack'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'lineNumber': lineNumber,
        if (name != null) 'name': name,
        'orderLineId': orderLineId,
        'qtyOrdered': qtyOrdered,
        'qtyPacked': qtyPacked,
        'qtyPicked': qtyPicked,
        'qtyToPack': qtyToPack,
        'sku': sku,
      };
}

/// An order found at the packing station.
class PackableOrder {
  final int orderId;
  final String orderNumber;
  final String status;
  final int warehouseId;

  const PackableOrder({
    required this.orderId,
    required this.orderNumber,
    required this.status,
    required this.warehouseId,
  });

  factory PackableOrder.fromJson(Map<String, dynamic> json) => PackableOrder(
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        status: json['status'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'orderId': orderId,
        'orderNumber': orderNumber,
        'status': status,
        'warehouseId': warehouseId,
      };
}

class PackingList {
  final int cartonCount;
  final List<PackingListCarton> cartons;
  final String? customerPo;
  final String? deliveryInstructions;
  final List<PackingListLine> lines;
  final int? loadId;
  final String? loadReference;
  /// Picked but not in a carton (shipped on the pallet)
  final List<PackingListItem> loose;
  final int orderId;
  final String orderNumber;
  final ManifestAddress? shipFrom;
  final ManifestAddress shipTo;
  final int totalUnits;

  const PackingList({
    required this.cartonCount,
    required this.cartons,
    this.customerPo,
    this.deliveryInstructions,
    required this.lines,
    this.loadId,
    this.loadReference,
    required this.loose,
    required this.orderId,
    required this.orderNumber,
    this.shipFrom,
    required this.shipTo,
    required this.totalUnits,
  });

  factory PackingList.fromJson(Map<String, dynamic> json) => PackingList(
        cartonCount: (json['cartonCount'] as num).toInt(),
        cartons: (json['cartons'] as List<dynamic>).map((e) => PackingListCarton.fromJson(e as Map<String, dynamic>)).toList(),
        customerPo: json['customerPo'] == null ? null : json['customerPo'] as String,
        deliveryInstructions: json['deliveryInstructions'] == null ? null : json['deliveryInstructions'] as String,
        lines: (json['lines'] as List<dynamic>).map((e) => PackingListLine.fromJson(e as Map<String, dynamic>)).toList(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        loadReference: json['loadReference'] == null ? null : json['loadReference'] as String,
        loose: (json['loose'] as List<dynamic>).map((e) => PackingListItem.fromJson(e as Map<String, dynamic>)).toList(),
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        shipFrom: json['shipFrom'] == null ? null : ManifestAddress.fromJson(json['shipFrom'] as Map<String, dynamic>),
        shipTo: ManifestAddress.fromJson(json['shipTo'] as Map<String, dynamic>),
        totalUnits: (json['totalUnits'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'cartonCount': cartonCount,
        'cartons': cartons.map((e) => e.toJson()).toList(),
        if (customerPo != null) 'customerPo': customerPo,
        if (deliveryInstructions != null) 'deliveryInstructions': deliveryInstructions,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (loadId != null) 'loadId': loadId,
        if (loadReference != null) 'loadReference': loadReference,
        'loose': loose.map((e) => e.toJson()).toList(),
        'orderId': orderId,
        'orderNumber': orderNumber,
        if (shipFrom != null) 'shipFrom': shipFrom?.toJson(),
        'shipTo': shipTo.toJson(),
        'totalUnits': totalUnits,
      };
}

class PackingListCarton {
  final List<PackingListItem> contents;
  final double? height;
  final double? length;
  /// 1, 2, … of `cartonCount`
  final int number;
  final String? sscc;
  final String? trackingNumber;
  final double? weight;
  final double? width;

  const PackingListCarton({
    required this.contents,
    this.height,
    this.length,
    required this.number,
    this.sscc,
    this.trackingNumber,
    this.weight,
    this.width,
  });

  factory PackingListCarton.fromJson(Map<String, dynamic> json) => PackingListCarton(
        contents: (json['contents'] as List<dynamic>).map((e) => PackingListItem.fromJson(e as Map<String, dynamic>)).toList(),
        height: json['height'] == null ? null : (json['height'] as num).toDouble(),
        length: json['length'] == null ? null : (json['length'] as num).toDouble(),
        number: (json['number'] as num).toInt(),
        sscc: json['sscc'] == null ? null : json['sscc'] as String,
        trackingNumber: json['trackingNumber'] == null ? null : json['trackingNumber'] as String,
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
        width: json['width'] == null ? null : (json['width'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'contents': contents.map((e) => e.toJson()).toList(),
        if (height != null) 'height': height,
        if (length != null) 'length': length,
        'number': number,
        if (sscc != null) 'sscc': sscc,
        if (trackingNumber != null) 'trackingNumber': trackingNumber,
        if (weight != null) 'weight': weight,
        if (width != null) 'width': width,
      };
}

class PackingListItem {
  final DateTime? bestBy;
  final String? lotScanCode;
  final String? name;
  final int qty;
  final String sku;

  const PackingListItem({
    this.bestBy,
    this.lotScanCode,
    this.name,
    required this.qty,
    required this.sku,
  });

  factory PackingListItem.fromJson(Map<String, dynamic> json) => PackingListItem(
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        name: json['name'] == null ? null : json['name'] as String,
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        if (name != null) 'name': name,
        'qty': qty,
        'sku': sku,
      };
}

class PackingListLine {
  final int lineNumber;
  final String? name;
  final int qtyOrdered;
  /// On this list
  final int qtyShipped;
  final String sku;

  const PackingListLine({
    required this.lineNumber,
    this.name,
    required this.qtyOrdered,
    required this.qtyShipped,
    required this.sku,
  });

  factory PackingListLine.fromJson(Map<String, dynamic> json) => PackingListLine(
        lineNumber: (json['lineNumber'] as num).toInt(),
        name: json['name'] == null ? null : json['name'] as String,
        qtyOrdered: (json['qtyOrdered'] as num).toInt(),
        qtyShipped: (json['qtyShipped'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'lineNumber': lineNumber,
        if (name != null) 'name': name,
        'qtyOrdered': qtyOrdered,
        'qtyShipped': qtyShipped,
        'sku': sku,
      };
}

class PackingView {
  final List<Carton> cartons;
  final List<PackLine> lines;
  final int orderId;
  final String orderNumber;
  final String? shipToName;
  final String status;
  /// Cartons suggested for what is still to pack; the packer may choose others
  final List<SuggestedCarton> suggested;
  /// SKUs with no size or weight, so the suggestion and weight check can't count them
  final List<String> unmeasuredSkus;
  final int warehouseId;

  const PackingView({
    required this.cartons,
    required this.lines,
    required this.orderId,
    required this.orderNumber,
    this.shipToName,
    required this.status,
    required this.suggested,
    required this.unmeasuredSkus,
    required this.warehouseId,
  });

  factory PackingView.fromJson(Map<String, dynamic> json) => PackingView(
        cartons: (json['cartons'] as List<dynamic>).map((e) => Carton.fromJson(e as Map<String, dynamic>)).toList(),
        lines: (json['lines'] as List<dynamic>).map((e) => PackLine.fromJson(e as Map<String, dynamic>)).toList(),
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        shipToName: json['shipToName'] == null ? null : json['shipToName'] as String,
        status: json['status'] as String,
        suggested: (json['suggested'] as List<dynamic>).map((e) => SuggestedCarton.fromJson(e as Map<String, dynamic>)).toList(),
        unmeasuredSkus: (json['unmeasuredSkus'] as List<dynamic>).map((e) => e as String).toList(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'cartons': cartons.map((e) => e.toJson()).toList(),
        'lines': lines.map((e) => e.toJson()).toList(),
        'orderId': orderId,
        'orderNumber': orderNumber,
        if (shipToName != null) 'shipToName': shipToName,
        'status': status,
        'suggested': suggested.map((e) => e.toJson()).toList(),
        'unmeasuredSkus': unmeasuredSkus,
        'warehouseId': warehouseId,
      };
}

class Pallet {
  /// METADATA: Active flag
  final bool? active;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  final int id;
  final int? loadId;
  final String scanCode;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  final int? warehouseId;

  const Pallet({
    this.active,
    this.createdAt,
    this.createdBy,
    required this.id,
    this.loadId,
    required this.scanCode,
    this.updatedAt,
    this.updatedBy,
    this.warehouseId,
  });

  factory Pallet.fromJson(Map<String, dynamic> json) => Pallet(
        active: json['active'] == null ? null : json['active'] as bool,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        scanCode: json['scanCode'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'id': id,
        if (loadId != null) 'loadId': loadId,
        'scanCode': scanCode,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

class PalletDto {
  /// Always set in a response (design.md §24.4)
  final int id;
  final int? loadId;
  final List<LotDto> lots;
  final String scanCode;
  final int? warehouseId;

  const PalletDto({
    required this.id,
    this.loadId,
    required this.lots,
    required this.scanCode,
    this.warehouseId,
  });

  factory PalletDto.fromJson(Map<String, dynamic> json) => PalletDto(
        id: (json['id'] as num).toInt(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        lots: (json['lots'] as List<dynamic>).map((e) => LotDto.fromJson(e as Map<String, dynamic>)).toList(),
        scanCode: json['scanCode'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        if (loadId != null) 'loadId': loadId,
        'lots': lots.map((e) => e.toJson()).toList(),
        'scanCode': scanCode,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// A pallet's label (design.md §19.4).
class PalletLabel {
  /// Top to bottom
  final List<LabelBarcode> barcodes;
  final DateTime? bestBy;
  /// PALLET, CASE, TOTE or CARTON
  final String containerType;
  final int? count;
  final String? countUom;
  /// GS1_128 or CODE128 (CODE128 when the LPN isn't an SSCC)
  final String format;
  /// 14 digits; with `gtinAi` 01 (the pallet is one trade unit) or 02 (with `count` of them)
  final String? gtin;
  final String? gtinAi;
  final String? itemName;
  final List<LabelLine> lines;
  final int? loadId;
  final String? loadReference;
  /// When every lot on it has the same one
  final String? lotCode;
  /// The pallet's scan code
  final String lpn;
  final String message;
  final int palletId;
  /// Base units in all
  final int qty;
  /// E.g. "4 CS" or "2 CS + 3 EA", when the pallet holds one item
  final String? qtyDisplay;
  /// The code the new LPN replaced, when it was relabelled now
  final String? replacedCode;
  /// The item, when the pallet holds one
  final String? sku;
  /// The LPN when it is an SSCC-18
  final String? sscc;
  final String? vendorName;
  final int? warehouseId;
  final String? warehouseName;

  const PalletLabel({
    required this.barcodes,
    this.bestBy,
    required this.containerType,
    this.count,
    this.countUom,
    required this.format,
    this.gtin,
    this.gtinAi,
    this.itemName,
    required this.lines,
    this.loadId,
    this.loadReference,
    this.lotCode,
    required this.lpn,
    required this.message,
    required this.palletId,
    required this.qty,
    this.qtyDisplay,
    this.replacedCode,
    this.sku,
    this.sscc,
    this.vendorName,
    this.warehouseId,
    this.warehouseName,
  });

  factory PalletLabel.fromJson(Map<String, dynamic> json) => PalletLabel(
        barcodes: (json['barcodes'] as List<dynamic>).map((e) => LabelBarcode.fromJson(e as Map<String, dynamic>)).toList(),
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        containerType: json['containerType'] as String,
        count: json['count'] == null ? null : (json['count'] as num).toInt(),
        countUom: json['countUom'] == null ? null : json['countUom'] as String,
        format: json['format'] as String,
        gtin: json['gtin'] == null ? null : json['gtin'] as String,
        gtinAi: json['gtinAi'] == null ? null : json['gtinAi'] as String,
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lines: (json['lines'] as List<dynamic>).map((e) => LabelLine.fromJson(e as Map<String, dynamic>)).toList(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        loadReference: json['loadReference'] == null ? null : json['loadReference'] as String,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lpn: json['lpn'] as String,
        message: json['message'] as String,
        palletId: (json['palletId'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        qtyDisplay: json['qtyDisplay'] == null ? null : json['qtyDisplay'] as String,
        replacedCode: json['replacedCode'] == null ? null : json['replacedCode'] as String,
        sku: json['sku'] == null ? null : json['sku'] as String,
        sscc: json['sscc'] == null ? null : json['sscc'] as String,
        vendorName: json['vendorName'] == null ? null : json['vendorName'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
        warehouseName: json['warehouseName'] == null ? null : json['warehouseName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'barcodes': barcodes.map((e) => e.toJson()).toList(),
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        'containerType': containerType,
        if (count != null) 'count': count,
        if (countUom != null) 'countUom': countUom,
        'format': format,
        if (gtin != null) 'gtin': gtin,
        if (gtinAi != null) 'gtinAi': gtinAi,
        if (itemName != null) 'itemName': itemName,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (loadId != null) 'loadId': loadId,
        if (loadReference != null) 'loadReference': loadReference,
        if (lotCode != null) 'lotCode': lotCode,
        'lpn': lpn,
        'message': message,
        'palletId': palletId,
        'qty': qty,
        if (qtyDisplay != null) 'qtyDisplay': qtyDisplay,
        if (replacedCode != null) 'replacedCode': replacedCode,
        if (sku != null) 'sku': sku,
        if (sscc != null) 'sscc': sscc,
        if (vendorName != null) 'vendorName': vendorName,
        if (warehouseId != null) 'warehouseId': warehouseId,
        if (warehouseName != null) 'warehouseName': warehouseName,
      };
}

/// A ship-from or ship-to address, as the provider takes it.
class ParcelAddress {
  final String? city;
  final String? country;
  final String? email;
  final String? name;
  final String? phone;
  final String? state;
  final String? street1;
  final String? street2;
  final String? zip;

  const ParcelAddress({
    this.city,
    this.country,
    this.email,
    this.name,
    this.phone,
    this.state,
    this.street1,
    this.street2,
    this.zip,
  });

  factory ParcelAddress.fromJson(Map<String, dynamic> json) => ParcelAddress(
        city: json['city'] == null ? null : json['city'] as String,
        country: json['country'] == null ? null : json['country'] as String,
        email: json['email'] == null ? null : json['email'] as String,
        name: json['name'] == null ? null : json['name'] as String,
        phone: json['phone'] == null ? null : json['phone'] as String,
        state: json['state'] == null ? null : json['state'] as String,
        street1: json['street1'] == null ? null : json['street1'] as String,
        street2: json['street2'] == null ? null : json['street2'] as String,
        zip: json['zip'] == null ? null : json['zip'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (city != null) 'city': city,
        if (country != null) 'country': country,
        if (email != null) 'email': email,
        if (name != null) 'name': name,
        if (phone != null) 'phone': phone,
        if (state != null) 'state': state,
        if (street1 != null) 'street1': street1,
        if (street2 != null) 'street2': street2,
        if (zip != null) 'zip': zip,
      };
}

class ParcelManifest {
  final String carrier;
  final int count;
  final String manifestId;
  /// The form the driver scans, from the provider
  final String? manifestUrl;
  final List<String> trackingNumbers;

  const ParcelManifest({
    required this.carrier,
    required this.count,
    required this.manifestId,
    this.manifestUrl,
    required this.trackingNumbers,
  });

  factory ParcelManifest.fromJson(Map<String, dynamic> json) => ParcelManifest(
        carrier: json['carrier'] as String,
        count: (json['count'] as num).toInt(),
        manifestId: json['manifestId'] as String,
        manifestUrl: json['manifestUrl'] == null ? null : json['manifestUrl'] as String,
        trackingNumbers: (json['trackingNumbers'] as List<dynamic>).map((e) => e as String).toList(),
      );

  Map<String, dynamic> toJson() => {
        'carrier': carrier,
        'count': count,
        'manifestId': manifestId,
        if (manifestUrl != null) 'manifestUrl': manifestUrl,
        'trackingNumbers': trackingNumbers,
      };
}

/// A carton's parcel shipment (without the label file).
class ParcelShipment {
  final String? carrier;
  final int cartonId;
  final DateTime? createdAt;
  final String? currency;
  final DateTime? deliveredAt;
  final DateTime? deliveryDate;
  final bool hasLabel;
  final int id;
  final int? loadId;
  final String? manifestUrl;
  final DateTime? manifestedAt;
  final int orderId;
  final String orderNumber;
  final String provider;
  final double? rate;
  final String? service;
  final String? sscc;
  /// RATED, LABELED, VOIDED, MANIFESTED or DELIVERED
  final String status;
  final String? trackingNumber;
  final String? trackingStatus;
  final int warehouseId;

  const ParcelShipment({
    this.carrier,
    required this.cartonId,
    this.createdAt,
    this.currency,
    this.deliveredAt,
    this.deliveryDate,
    required this.hasLabel,
    required this.id,
    this.loadId,
    this.manifestUrl,
    this.manifestedAt,
    required this.orderId,
    required this.orderNumber,
    required this.provider,
    this.rate,
    this.service,
    this.sscc,
    required this.status,
    this.trackingNumber,
    this.trackingStatus,
    required this.warehouseId,
  });

  factory ParcelShipment.fromJson(Map<String, dynamic> json) => ParcelShipment(
        carrier: json['carrier'] == null ? null : json['carrier'] as String,
        cartonId: (json['cartonId'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        currency: json['currency'] == null ? null : json['currency'] as String,
        deliveredAt: json['deliveredAt'] == null ? null : DateTime.parse(json['deliveredAt'] as String),
        deliveryDate: json['deliveryDate'] == null ? null : DateTime.parse(json['deliveryDate'] as String),
        hasLabel: json['hasLabel'] as bool,
        id: (json['id'] as num).toInt(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        manifestUrl: json['manifestUrl'] == null ? null : json['manifestUrl'] as String,
        manifestedAt: json['manifestedAt'] == null ? null : DateTime.parse(json['manifestedAt'] as String),
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        provider: json['provider'] as String,
        rate: json['rate'] == null ? null : (json['rate'] as num).toDouble(),
        service: json['service'] == null ? null : json['service'] as String,
        sscc: json['sscc'] == null ? null : json['sscc'] as String,
        status: json['status'] as String,
        trackingNumber: json['trackingNumber'] == null ? null : json['trackingNumber'] as String,
        trackingStatus: json['trackingStatus'] == null ? null : json['trackingStatus'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrier != null) 'carrier': carrier,
        'cartonId': cartonId,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (currency != null) 'currency': currency,
        if (deliveredAt != null) 'deliveredAt': deliveredAt?.toUtc().toIso8601String(),
        if (deliveryDate != null) 'deliveryDate': deliveryDate?.toUtc().toIso8601String(),
        'hasLabel': hasLabel,
        'id': id,
        if (loadId != null) 'loadId': loadId,
        if (manifestUrl != null) 'manifestUrl': manifestUrl,
        if (manifestedAt != null) 'manifestedAt': manifestedAt?.toUtc().toIso8601String(),
        'orderId': orderId,
        'orderNumber': orderNumber,
        'provider': provider,
        if (rate != null) 'rate': rate,
        if (service != null) 'service': service,
        if (sscc != null) 'sscc': sscc,
        'status': status,
        if (trackingNumber != null) 'trackingNumber': trackingNumber,
        if (trackingStatus != null) 'trackingStatus': trackingStatus,
        'warehouseId': warehouseId,
      };
}

/// A point of the Pareto curve: after the SKUs up to this rank, this share of the basis.
class ParetoPoint {
  final String abcClass;
  /// % of the basis taken by SKUs up to this one
  final double cumulativePct;
  final int rank;
  final String sku;

  const ParetoPoint({
    required this.abcClass,
    required this.cumulativePct,
    required this.rank,
    required this.sku,
  });

  factory ParetoPoint.fromJson(Map<String, dynamic> json) => ParetoPoint(
        abcClass: json['abcClass'] as String,
        cumulativePct: (json['cumulativePct'] as num).toDouble(),
        rank: (json['rank'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'abcClass': abcClass,
        'cumulativePct': cumulativePct,
        'rank': rank,
        'sku': sku,
      };
}

/// A new password for the caller (`PUT /api/me/password`): the current one proves it's them.
class PasswordChangeDto {
  final String currentPassword;
  final String newPassword;

  const PasswordChangeDto({
    required this.currentPassword,
    required this.newPassword,
  });

  factory PasswordChangeDto.fromJson(Map<String, dynamic> json) => PasswordChangeDto(
        currentPassword: json['currentPassword'] as String,
        newPassword: json['newPassword'] as String,
      );

  Map<String, dynamic> toJson() => {
        'currentPassword': currentPassword,
        'newPassword': newPassword,
      };
}

/// A new password set by an admin (`PUT /api/users/{id}/password`).
class PasswordResetDto {
  final String password;

  const PasswordResetDto({
    required this.password,
  });

  factory PasswordResetDto.fromJson(Map<String, dynamic> json) => PasswordResetDto(
        password: json['password'] as String,
      );

  Map<String, dynamic> toJson() => {
        'password': password,
      };
}

class PerformanceReport {
  final String from;
  /// worker, team, kind or day
  final String groupBy;
  final List<PerformanceRow> rows;
  final String to;
  final PerformanceRow total;

  const PerformanceReport({
    required this.from,
    required this.groupBy,
    required this.rows,
    required this.to,
    required this.total,
  });

  factory PerformanceReport.fromJson(Map<String, dynamic> json) => PerformanceReport(
        from: json['from'] as String,
        groupBy: json['groupBy'] as String,
        rows: (json['rows'] as List<dynamic>).map((e) => PerformanceRow.fromJson(e as Map<String, dynamic>)).toList(),
        to: json['to'] as String,
        total: PerformanceRow.fromJson(json['total'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'from': from,
        'groupBy': groupBy,
        'rows': rows.map((e) => e.toJson()).toList(),
        'to': to,
        'total': total.toJson(),
      };
}

/// Productivity of one worker, team, kind of work or day.
class PerformanceRow {
  /// Seconds clocked in; none when grouped by kind
  final int? clockedSeconds;
  /// Seconds spent on the timed tasks
  final int directSeconds;
  /// Standard seconds earned by the timed tasks
  final double earnedSeconds;
  final int? indirectSeconds;
  /// The user id, shift number, task kind or date
  final String key;
  final String label;
  final int lines;
  final double? linesPerHour;
  /// Earned ÷ direct, as a percentage; 100 is at standard
  final double? performance;
  /// Scans the server refused while confirming (a wrong location, item or pallet)
  final int refusedScans;
  /// Tasks that ended short
  final int shorts;
  final int tasks;
  final double? tasksPerHour;
  /// Tasks timed on a handheld, the ones performance is measured on
  final int timedTasks;
  /// Clocked time that is neither a task nor an indirect activity
  final int? unaccountedSeconds;
  final int units;
  /// Per hour clocked in (per hour on tasks when grouped by kind)
  final double? unitsPerHour;
  /// Direct ÷ clocked, as a percentage
  final double? utilization;

  const PerformanceRow({
    this.clockedSeconds,
    required this.directSeconds,
    required this.earnedSeconds,
    this.indirectSeconds,
    required this.key,
    required this.label,
    required this.lines,
    this.linesPerHour,
    this.performance,
    required this.refusedScans,
    required this.shorts,
    required this.tasks,
    this.tasksPerHour,
    required this.timedTasks,
    this.unaccountedSeconds,
    required this.units,
    this.unitsPerHour,
    this.utilization,
  });

  factory PerformanceRow.fromJson(Map<String, dynamic> json) => PerformanceRow(
        clockedSeconds: json['clockedSeconds'] == null ? null : (json['clockedSeconds'] as num).toInt(),
        directSeconds: (json['directSeconds'] as num).toInt(),
        earnedSeconds: (json['earnedSeconds'] as num).toDouble(),
        indirectSeconds: json['indirectSeconds'] == null ? null : (json['indirectSeconds'] as num).toInt(),
        key: json['key'] as String,
        label: json['label'] as String,
        lines: (json['lines'] as num).toInt(),
        linesPerHour: json['linesPerHour'] == null ? null : (json['linesPerHour'] as num).toDouble(),
        performance: json['performance'] == null ? null : (json['performance'] as num).toDouble(),
        refusedScans: (json['refusedScans'] as num).toInt(),
        shorts: (json['shorts'] as num).toInt(),
        tasks: (json['tasks'] as num).toInt(),
        tasksPerHour: json['tasksPerHour'] == null ? null : (json['tasksPerHour'] as num).toDouble(),
        timedTasks: (json['timedTasks'] as num).toInt(),
        unaccountedSeconds: json['unaccountedSeconds'] == null ? null : (json['unaccountedSeconds'] as num).toInt(),
        units: (json['units'] as num).toInt(),
        unitsPerHour: json['unitsPerHour'] == null ? null : (json['unitsPerHour'] as num).toDouble(),
        utilization: json['utilization'] == null ? null : (json['utilization'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (clockedSeconds != null) 'clockedSeconds': clockedSeconds,
        'directSeconds': directSeconds,
        'earnedSeconds': earnedSeconds,
        if (indirectSeconds != null) 'indirectSeconds': indirectSeconds,
        'key': key,
        'label': label,
        'lines': lines,
        if (linesPerHour != null) 'linesPerHour': linesPerHour,
        if (performance != null) 'performance': performance,
        'refusedScans': refusedScans,
        'shorts': shorts,
        'tasks': tasks,
        if (tasksPerHour != null) 'tasksPerHour': tasksPerHour,
        'timedTasks': timedTasks,
        if (unaccountedSeconds != null) 'unaccountedSeconds': unaccountedSeconds,
        'units': units,
        if (unitsPerHour != null) 'unitsPerHour': unitsPerHour,
        if (utilization != null) 'utilization': utilization,
      };
}

abstract final class Permission {
  static const manageUsers = 'MANAGE_USERS';
  static const manageSettings = 'MANAGE_SETTINGS';
  static const manageIntegrations = 'MANAGE_INTEGRATIONS';
  static const manageOperations = 'MANAGE_OPERATIONS';
  static const resolveExceptions = 'RESOLVE_EXCEPTIONS';
  static const manageCounts = 'MANAGE_COUNTS';
  static const manageMaintenance = 'MANAGE_MAINTENANCE';
  static const manageWorkforce = 'MANAGE_WORKFORCE';
  static const viewFinancials = 'VIEW_FINANCIALS';
  static const floorWork = 'FLOOR_WORK';
  static const approveAdjustments = 'APPROVE_ADJUSTMENTS';
  static const manageQuality = 'MANAGE_QUALITY';
  static const bookAppointments = 'BOOK_APPOINTMENTS';
  static const manageReturns = 'MANAGE_RETURNS';
  static const values = <String>[manageUsers, manageSettings, manageIntegrations, manageOperations, resolveExceptions, manageCounts, manageMaintenance, manageWorkforce, viewFinancials, floorWork, approveAdjustments, manageQuality, bookAppointments, manageReturns];
}

class Pick {
  /// Who has the task
  final String? assignedToName;
  /// Made from stock cross-docked from receiving (design.md §17.8)
  final bool crossDocked;
  /// The pallet the lot is on now (before the pick, the source pallet)
  final String? fromPalletScanCode;
  final int id;
  final DateTime? itemBestByDate;
  final int loadId;
  final int loadLineId;
  final int lotId;
  /// The outbound pallet, once picked
  final String? palletScanCode;
  final DateTime? pickedAt;
  final int qty;
  final String sku;
  /// PENDING, PICKED or CANCELLED
  final String status;
  /// Where to pick from
  final String? storageName;
  final String? storageScanCode;
  /// The pick's task on the handheld (design.md §17.3)
  final int? taskId;
  /// OPEN, ASSIGNED, IN_PROGRESS, DONE, SHORT or CANCELLED
  final String? taskStatus;

  const Pick({
    this.assignedToName,
    required this.crossDocked,
    this.fromPalletScanCode,
    required this.id,
    this.itemBestByDate,
    required this.loadId,
    required this.loadLineId,
    required this.lotId,
    this.palletScanCode,
    this.pickedAt,
    required this.qty,
    required this.sku,
    required this.status,
    this.storageName,
    this.storageScanCode,
    this.taskId,
    this.taskStatus,
  });

  factory Pick.fromJson(Map<String, dynamic> json) => Pick(
        assignedToName: json['assignedToName'] == null ? null : json['assignedToName'] as String,
        crossDocked: json['crossDocked'] as bool,
        fromPalletScanCode: json['fromPalletScanCode'] == null ? null : json['fromPalletScanCode'] as String,
        id: (json['id'] as num).toInt(),
        itemBestByDate: json['itemBestByDate'] == null ? null : DateTime.parse(json['itemBestByDate'] as String),
        loadId: (json['loadId'] as num).toInt(),
        loadLineId: (json['loadLineId'] as num).toInt(),
        lotId: (json['lotId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        pickedAt: json['pickedAt'] == null ? null : DateTime.parse(json['pickedAt'] as String),
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
        status: json['status'] as String,
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
        storageScanCode: json['storageScanCode'] == null ? null : json['storageScanCode'] as String,
        taskId: json['taskId'] == null ? null : (json['taskId'] as num).toInt(),
        taskStatus: json['taskStatus'] == null ? null : json['taskStatus'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (assignedToName != null) 'assignedToName': assignedToName,
        'crossDocked': crossDocked,
        if (fromPalletScanCode != null) 'fromPalletScanCode': fromPalletScanCode,
        'id': id,
        if (itemBestByDate != null) 'itemBestByDate': itemBestByDate?.toUtc().toIso8601String(),
        'loadId': loadId,
        'loadLineId': loadLineId,
        'lotId': lotId,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        if (pickedAt != null) 'pickedAt': pickedAt?.toUtc().toIso8601String(),
        'qty': qty,
        'sku': sku,
        'status': status,
        if (storageName != null) 'storageName': storageName,
        if (storageScanCode != null) 'storageScanCode': storageScanCode,
        if (taskId != null) 'taskId': taskId,
        if (taskStatus != null) 'taskStatus': taskStatus,
      };
}

/// A pick face with its fill level.
class PickFace {
  final bool active;
  /// On hand less pending picks
  final int available;
  final int id;
  final String? itemName;
  final int maxQty;
  /// Base units
  final int minQty;
  /// Stored in the face now
  final int onHand;
  /// Replenished in whole units of this (e.g. CASE); empty = base units
  final String? replenishUom;
  final String sku;
  final int storageId;
  final String storageName;
  final String storageScanCode;
  /// The live REPLENISH task, if any
  final int? taskId;
  final int? taskQty;
  final String? taskStatus;
  final int warehouseId;

  const PickFace({
    required this.active,
    required this.available,
    required this.id,
    this.itemName,
    required this.maxQty,
    required this.minQty,
    required this.onHand,
    this.replenishUom,
    required this.sku,
    required this.storageId,
    required this.storageName,
    required this.storageScanCode,
    this.taskId,
    this.taskQty,
    this.taskStatus,
    required this.warehouseId,
  });

  factory PickFace.fromJson(Map<String, dynamic> json) => PickFace(
        active: json['active'] as bool,
        available: (json['available'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        maxQty: (json['maxQty'] as num).toInt(),
        minQty: (json['minQty'] as num).toInt(),
        onHand: (json['onHand'] as num).toInt(),
        replenishUom: json['replenishUom'] == null ? null : json['replenishUom'] as String,
        sku: json['sku'] as String,
        storageId: (json['storageId'] as num).toInt(),
        storageName: json['storageName'] as String,
        storageScanCode: json['storageScanCode'] as String,
        taskId: json['taskId'] == null ? null : (json['taskId'] as num).toInt(),
        taskQty: json['taskQty'] == null ? null : (json['taskQty'] as num).toInt(),
        taskStatus: json['taskStatus'] == null ? null : json['taskStatus'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'active': active,
        'available': available,
        'id': id,
        if (itemName != null) 'itemName': itemName,
        'maxQty': maxQty,
        'minQty': minQty,
        'onHand': onHand,
        if (replenishUom != null) 'replenishUom': replenishUom,
        'sku': sku,
        'storageId': storageId,
        'storageName': storageName,
        'storageScanCode': storageScanCode,
        if (taskId != null) 'taskId': taskId,
        if (taskQty != null) 'taskQty': taskQty,
        if (taskStatus != null) 'taskStatus': taskStatus,
        'warehouseId': warehouseId,
      };
}

/// Creating or changing a pick face. Quantities are in `uom` (base units when left out).
class PickFaceDto {
  final bool? active;
  final int maxQty;
  final int minQty;
  final String? replenishUom;
  final String sku;
  final int storageId;
  /// The unit min and max are entered in
  final String? uom;

  const PickFaceDto({
    this.active,
    required this.maxQty,
    required this.minQty,
    this.replenishUom,
    required this.sku,
    required this.storageId,
    this.uom,
  });

  factory PickFaceDto.fromJson(Map<String, dynamic> json) => PickFaceDto(
        active: json['active'] == null ? null : json['active'] as bool,
        maxQty: (json['maxQty'] as num).toInt(),
        minQty: (json['minQty'] as num).toInt(),
        replenishUom: json['replenishUom'] == null ? null : json['replenishUom'] as String,
        sku: json['sku'] as String,
        storageId: (json['storageId'] as num).toInt(),
        uom: json['uom'] == null ? null : json['uom'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        'maxQty': maxQty,
        'minQty': minQty,
        if (replenishUom != null) 'replenishUom': replenishUom,
        'sku': sku,
        'storageId': storageId,
        if (uom != null) 'uom': uom,
      };
}

/// A pick task with everything a picker needs to see.
class PickTask {
  final int? assignedTo;
  final String? assignedToName;
  final DateTime? bestBy;
  final DateTime? finishedAt;
  /// BATCH: the tasks picked together share the lead task's id
  final int? groupId;
  final int? groupOrders;
  /// BATCH: the total to pick for the group, and how many orders it is for
  final int? groupQty;
  final int id;
  final String? itemName;
  final DateTime? loadExpected;
  final int loadId;
  final String? loadReference;
  final int lotId;
  /// The lot's own code, when it has one
  final String? lotScanCode;
  final int? orderId;
  /// The order the pick is for, if any
  final String? orderNumber;
  /// The pallet the lot is on
  final String? palletScanCode;
  final int pickId;
  /// 1 (most urgent) to 5
  final int priority;
  /// Base units to pick
  final int qty;
  /// The quantity in the item's units, e.g. "1 PL + 2 CS"
  final String? qtyDisplay;
  /// NONE, OUTBOUND or FULL: scan one serial per unit when not NONE (design.md §16.8)
  final String? serialTracking;
  final int? shortQty;
  final String? shortReason;
  final String sku;
  final DateTime? startedAt;
  /// OPEN, ASSIGNED, IN_PROGRESS, DONE, SHORT or CANCELLED
  final String status;
  /// Where to pick from: a storage location, or (for stock not yet put away) the pallet
  final int? storageId;
  final String? storageName;
  final String? storageRegion;
  final String? storageScanCode;
  /// CLUSTER: the tote this order's picks go into
  final String? toteScanCode;
  final int warehouseId;
  /// The wave the task was released in (design.md §17.6)
  final int? waveId;
  final String? waveName;
  /// DISCRETE, BATCH, CLUSTER or ZONE
  final String? waveStrategy;

  const PickTask({
    this.assignedTo,
    this.assignedToName,
    this.bestBy,
    this.finishedAt,
    this.groupId,
    this.groupOrders,
    this.groupQty,
    required this.id,
    this.itemName,
    this.loadExpected,
    required this.loadId,
    this.loadReference,
    required this.lotId,
    this.lotScanCode,
    this.orderId,
    this.orderNumber,
    this.palletScanCode,
    required this.pickId,
    required this.priority,
    required this.qty,
    this.qtyDisplay,
    this.serialTracking,
    this.shortQty,
    this.shortReason,
    required this.sku,
    this.startedAt,
    required this.status,
    this.storageId,
    this.storageName,
    this.storageRegion,
    this.storageScanCode,
    this.toteScanCode,
    required this.warehouseId,
    this.waveId,
    this.waveName,
    this.waveStrategy,
  });

  factory PickTask.fromJson(Map<String, dynamic> json) => PickTask(
        assignedTo: json['assignedTo'] == null ? null : (json['assignedTo'] as num).toInt(),
        assignedToName: json['assignedToName'] == null ? null : json['assignedToName'] as String,
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        finishedAt: json['finishedAt'] == null ? null : DateTime.parse(json['finishedAt'] as String),
        groupId: json['groupId'] == null ? null : (json['groupId'] as num).toInt(),
        groupOrders: json['groupOrders'] == null ? null : (json['groupOrders'] as num).toInt(),
        groupQty: json['groupQty'] == null ? null : (json['groupQty'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        loadExpected: json['loadExpected'] == null ? null : DateTime.parse(json['loadExpected'] as String),
        loadId: (json['loadId'] as num).toInt(),
        loadReference: json['loadReference'] == null ? null : json['loadReference'] as String,
        lotId: (json['lotId'] as num).toInt(),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        orderId: json['orderId'] == null ? null : (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] == null ? null : json['orderNumber'] as String,
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        pickId: (json['pickId'] as num).toInt(),
        priority: (json['priority'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        qtyDisplay: json['qtyDisplay'] == null ? null : json['qtyDisplay'] as String,
        serialTracking: json['serialTracking'] == null ? null : json['serialTracking'] as String,
        shortQty: json['shortQty'] == null ? null : (json['shortQty'] as num).toInt(),
        shortReason: json['shortReason'] == null ? null : json['shortReason'] as String,
        sku: json['sku'] as String,
        startedAt: json['startedAt'] == null ? null : DateTime.parse(json['startedAt'] as String),
        status: json['status'] as String,
        storageId: json['storageId'] == null ? null : (json['storageId'] as num).toInt(),
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
        storageRegion: json['storageRegion'] == null ? null : json['storageRegion'] as String,
        storageScanCode: json['storageScanCode'] == null ? null : json['storageScanCode'] as String,
        toteScanCode: json['toteScanCode'] == null ? null : json['toteScanCode'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
        waveId: json['waveId'] == null ? null : (json['waveId'] as num).toInt(),
        waveName: json['waveName'] == null ? null : json['waveName'] as String,
        waveStrategy: json['waveStrategy'] == null ? null : json['waveStrategy'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (assignedTo != null) 'assignedTo': assignedTo,
        if (assignedToName != null) 'assignedToName': assignedToName,
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        if (finishedAt != null) 'finishedAt': finishedAt?.toUtc().toIso8601String(),
        if (groupId != null) 'groupId': groupId,
        if (groupOrders != null) 'groupOrders': groupOrders,
        if (groupQty != null) 'groupQty': groupQty,
        'id': id,
        if (itemName != null) 'itemName': itemName,
        if (loadExpected != null) 'loadExpected': loadExpected?.toUtc().toIso8601String(),
        'loadId': loadId,
        if (loadReference != null) 'loadReference': loadReference,
        'lotId': lotId,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        if (orderId != null) 'orderId': orderId,
        if (orderNumber != null) 'orderNumber': orderNumber,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'pickId': pickId,
        'priority': priority,
        'qty': qty,
        if (qtyDisplay != null) 'qtyDisplay': qtyDisplay,
        if (serialTracking != null) 'serialTracking': serialTracking,
        if (shortQty != null) 'shortQty': shortQty,
        if (shortReason != null) 'shortReason': shortReason,
        'sku': sku,
        if (startedAt != null) 'startedAt': startedAt?.toUtc().toIso8601String(),
        'status': status,
        if (storageId != null) 'storageId': storageId,
        if (storageName != null) 'storageName': storageName,
        if (storageRegion != null) 'storageRegion': storageRegion,
        if (storageScanCode != null) 'storageScanCode': storageScanCode,
        if (toteScanCode != null) 'toteScanCode': toteScanCode,
        'warehouseId': warehouseId,
        if (waveId != null) 'waveId': waveId,
        if (waveName != null) 'waveName': waveName,
        if (waveStrategy != null) 'waveStrategy': waveStrategy,
      };
}

/// Where an arriving trailer was put.
class Placement {
  final int? dockId;
  /// "Dock #1", "Spot S1" or "Not placed (no spot free)"
  final String location;
  /// EMPTY or LOADED
  final String state;
  final int trailerId;
  final String trailerNumber;
  final int? yardSpotId;

  const Placement({
    this.dockId,
    required this.location,
    required this.state,
    required this.trailerId,
    required this.trailerNumber,
    this.yardSpotId,
  });

  factory Placement.fromJson(Map<String, dynamic> json) => Placement(
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        location: json['location'] as String,
        state: json['state'] as String,
        trailerId: (json['trailerId'] as num).toInt(),
        trailerNumber: json['trailerNumber'] as String,
        yardSpotId: json['yardSpotId'] == null ? null : (json['yardSpotId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (dockId != null) 'dockId': dockId,
        'location': location,
        'state': state,
        'trailerId': trailerId,
        'trailerNumber': trailerNumber,
        if (yardSpotId != null) 'yardSpotId': yardSpotId,
      };
}

class PlanLineDto {
  final int orderLineId;
  /// In base units; at most what isn't planned yet
  final int qty;

  const PlanLineDto({
    required this.orderLineId,
    required this.qty,
  });

  factory PlanLineDto.fromJson(Map<String, dynamic> json) => PlanLineDto(
        orderLineId: (json['orderLineId'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'orderLineId': orderLineId,
        'qty': qty,
      };
}

/// Suggest (and optionally create) loads for a day's open orders.
class PlanLoadsDto {
  /// Orders due to ship on or before this day (YYYY-MM-DD) are planned
  final String date;
  /// carrier, customer or ship_method
  final String groupBy;
  /// Only these orders, whatever their ship date (e.g. "put this order on a new load")
  final List<int>? orderIds;
  /// true: only show the groups; false: create a SCHEDULED load for each
  final bool? preview;
  final int warehouseId;

  const PlanLoadsDto({
    required this.date,
    required this.groupBy,
    this.orderIds,
    this.preview,
    required this.warehouseId,
  });

  factory PlanLoadsDto.fromJson(Map<String, dynamic> json) => PlanLoadsDto(
        date: json['date'] as String,
        groupBy: json['groupBy'] as String,
        orderIds: json['orderIds'] == null ? null : (json['orderIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        preview: json['preview'] == null ? null : json['preview'] as bool,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'date': date,
        'groupBy': groupBy,
        if (orderIds != null) 'orderIds': orderIds,
        if (preview != null) 'preview': preview,
        'warehouseId': warehouseId,
      };
}

/// Plan whole orders, or chosen lines and quantities, onto a shipping load.
class PlanOrdersDto {
  /// Lines to plan in part (a partial shipment)
  final List<PlanLineDto>? lines;
  /// Orders to plan in full (whatever isn't planned yet)
  final List<int>? orderIds;

  const PlanOrdersDto({
    this.lines,
    this.orderIds,
  });

  factory PlanOrdersDto.fromJson(Map<String, dynamic> json) => PlanOrdersDto(
        lines: json['lines'] == null ? null : (json['lines'] as List<dynamic>).map((e) => PlanLineDto.fromJson(e as Map<String, dynamic>)).toList(),
        orderIds: json['orderIds'] == null ? null : (json['orderIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
      );

  Map<String, dynamic> toJson() => {
        if (lines != null) 'lines': lines?.map((e) => e.toJson()).toList(),
        if (orderIds != null) 'orderIds': orderIds,
      };
}

/// A group of orders that goes on one load.
class PlannedLoad {
  /// The carrier, customer or ship method shared by the group ("–" when unset)
  final String group;
  /// The new load, unless previewing
  final int? loadId;
  final List<int> orderIds;
  final List<String> orderNumbers;
  /// Base units still to plan
  final int qty;

  const PlannedLoad({
    required this.group,
    this.loadId,
    required this.orderIds,
    required this.orderNumbers,
    required this.qty,
  });

  factory PlannedLoad.fromJson(Map<String, dynamic> json) => PlannedLoad(
        group: json['group'] as String,
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        orderIds: (json['orderIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        orderNumbers: (json['orderNumbers'] as List<dynamic>).map((e) => e as String).toList(),
        qty: (json['qty'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'group': group,
        if (loadId != null) 'loadId': loadId,
        'orderIds': orderIds,
        'orderNumbers': orderNumbers,
        'qty': qty,
      };
}

class PlatformLoginDto {
  /// The 6-digit code from their authenticator app
  final String code;
  final String password;
  final String username;

  const PlatformLoginDto({
    required this.code,
    required this.password,
    required this.username,
  });

  factory PlatformLoginDto.fromJson(Map<String, dynamic> json) => PlatformLoginDto(
        code: json['code'] as String,
        password: json['password'] as String,
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        'code': code,
        'password': password,
        'username': username,
      };
}

class PlatformSession {
  /// Seconds until it expires
  final int expiresIn;
  final String token;
  final String username;

  const PlatformSession({
    required this.expiresIn,
    required this.token,
    required this.username,
  });

  factory PlatformSession.fromJson(Map<String, dynamic> json) => PlatformSession(
        expiresIn: (json['expiresIn'] as num).toInt(),
        token: json['token'] as String,
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        'expiresIn': expiresIn,
        'token': token,
        'username': username,
      };
}

/// A problem the check found. Errors block publishing; warnings don't.
class Problem {
  /// e.g. OVERLAP, OFF_FLOOR, NARROW_AISLE, DOCK_BLOCKED, NO_NAMING_TEMPLATE, DUPLICATE_NAME
  final String code;
  final String message;
  /// The objects concerned
  final List<String> objectKeys;
  /// ERROR or WARNING
  final String severity;

  const Problem({
    required this.code,
    required this.message,
    required this.objectKeys,
    required this.severity,
  });

  factory Problem.fromJson(Map<String, dynamic> json) => Problem(
        code: json['code'] as String,
        message: json['message'] as String,
        objectKeys: (json['objectKeys'] as List<dynamic>).map((e) => e as String).toList(),
        severity: json['severity'] as String,
      );

  Map<String, dynamic> toJson() => {
        'code': code,
        'message': message,
        'objectKeys': objectKeys,
        'severity': severity,
      };
}

/// The caller's own name and email (`PUT /api/me`).
class ProfileUpdateDto {
  final String emailAddress;
  final String firstName;
  final String lastName;

  const ProfileUpdateDto({
    required this.emailAddress,
    required this.firstName,
    required this.lastName,
  });

  factory ProfileUpdateDto.fromJson(Map<String, dynamic> json) => ProfileUpdateDto(
        emailAddress: json['emailAddress'] as String,
        firstName: json['firstName'] as String,
        lastName: json['lastName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'emailAddress': emailAddress,
        'firstName': firstName,
        'lastName': lastName,
      };
}

/// Where a recall stands, in base units.
class Progress {
  /// Everything the ledger says came in under the recalled lots
  final int affected;
  final int disposed;
  final int inTransit;
  final int onHand;
  final int recovered;
  final int sentToVendor;
  final int shipped;
  /// Shipped, not recovered and not written off
  final int withCustomers;

  const Progress({
    required this.affected,
    required this.disposed,
    required this.inTransit,
    required this.onHand,
    required this.recovered,
    required this.sentToVendor,
    required this.shipped,
    required this.withCustomers,
  });

  factory Progress.fromJson(Map<String, dynamic> json) => Progress(
        affected: (json['affected'] as num).toInt(),
        disposed: (json['disposed'] as num).toInt(),
        inTransit: (json['inTransit'] as num).toInt(),
        onHand: (json['onHand'] as num).toInt(),
        recovered: (json['recovered'] as num).toInt(),
        sentToVendor: (json['sentToVendor'] as num).toInt(),
        shipped: (json['shipped'] as num).toInt(),
        withCustomers: (json['withCustomers'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'affected': affected,
        'disposed': disposed,
        'inTransit': inTransit,
        'onHand': onHand,
        'recovered': recovered,
        'sentToVendor': sentToVendor,
        'shipped': shipped,
        'withCustomers': withCustomers,
      };
}

/// What publishing did.
class PublishResult {
  final int added;
  final int changed;
  final int removed;
  final LayoutVersion version;
  /// Locations given a walk order (`pick_sequence`) from the aisles; 0 without aisles
  final int walkOrder;

  const PublishResult({
    required this.added,
    required this.changed,
    required this.removed,
    required this.version,
    required this.walkOrder,
  });

  factory PublishResult.fromJson(Map<String, dynamic> json) => PublishResult(
        added: (json['added'] as num).toInt(),
        changed: (json['changed'] as num).toInt(),
        removed: (json['removed'] as num).toInt(),
        version: LayoutVersion.fromJson(json['version'] as Map<String, dynamic>),
        walkOrder: (json['walkOrder'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'added': added,
        'changed': changed,
        'removed': removed,
        'version': version.toJson(),
        'walkOrder': walkOrder,
      };
}

class PunchTimeDto {
  final String clockInTime;
  final String? clockOutTime;
  final int id;
  final int timeWorked;

  const PunchTimeDto({
    required this.clockInTime,
    this.clockOutTime,
    required this.id,
    required this.timeWorked,
  });

  factory PunchTimeDto.fromJson(Map<String, dynamic> json) => PunchTimeDto(
        clockInTime: json['clockInTime'] as String,
        clockOutTime: json['clockOutTime'] == null ? null : json['clockOutTime'] as String,
        id: (json['id'] as num).toInt(),
        timeWorked: (json['timeWorked'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'clockInTime': clockInTime,
        if (clockOutTime != null) 'clockOutTime': clockOutTime,
        'id': id,
        'timeWorked': timeWorked,
      };
}

/// The app's push token for this device (the `X-Device-Id` header).
class PushDeviceDto {
  /// ANDROID or IOS
  final String platform;
  /// The FCM registration token
  final String pushToken;

  const PushDeviceDto({
    required this.platform,
    required this.pushToken,
  });

  factory PushDeviceDto.fromJson(Map<String, dynamic> json) => PushDeviceDto(
        platform: json['platform'] as String,
        pushToken: json['pushToken'] as String,
      );

  Map<String, dynamic> toJson() => {
        'platform': platform,
        'pushToken': pushToken,
      };
}

/// What the user wants pushed to their devices.
class PushPreferences {
  /// Errors (level 0) on exceptions they subscribe to
  final bool exceptions;
  /// Their print jobs failing
  final bool printJobs;
  /// Tasks a supervisor assigns to them
  final bool tasks;

  const PushPreferences({
    required this.exceptions,
    required this.printJobs,
    required this.tasks,
  });

  factory PushPreferences.fromJson(Map<String, dynamic> json) => PushPreferences(
        exceptions: json['exceptions'] as bool,
        printJobs: json['printJobs'] as bool,
        tasks: json['tasks'] as bool,
      );

  Map<String, dynamic> toJson() => {
        'exceptions': exceptions,
        'printJobs': printJobs,
        'tasks': tasks,
      };
}

/// Whether the server can push, and what the user chose.
class PushSettings {
  /// False when the server has no FCM credentials: nothing is pushed
  final bool enabled;
  final PushPreferences preferences;

  const PushSettings({
    required this.enabled,
    required this.preferences,
  });

  factory PushSettings.fromJson(Map<String, dynamic> json) => PushSettings(
        enabled: json['enabled'] as bool,
        preferences: PushPreferences.fromJson(json['preferences'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'enabled': enabled,
        'preferences': preferences.toJson(),
      };
}

/// The storage location a pallet was put in.
class PutawayDto {
  /// The scan code of the storage location
  final String storageScanCode;

  const PutawayDto({
    required this.storageScanCode,
  });

  factory PutawayDto.fromJson(Map<String, dynamic> json) => PutawayDto(
        storageScanCode: json['storageScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'storageScanCode': storageScanCode,
      };
}

/// The result of a putaway.
class PutawayResult {
  /// How many lots were stored
  final int lots;
  final int palletId;
  final StorageLocation storage;

  const PutawayResult({
    required this.lots,
    required this.palletId,
    required this.storage,
  });

  factory PutawayResult.fromJson(Map<String, dynamic> json) => PutawayResult(
        lots: (json['lots'] as num).toInt(),
        palletId: (json['palletId'] as num).toInt(),
        storage: StorageLocation.fromJson(json['storage'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'lots': lots,
        'palletId': palletId,
        'storage': storage.toJson(),
      };
}

class PutawaySuggestion {
  final int lotId;
  final String scanCode;
  final int storageId;
  final String storageName;

  const PutawaySuggestion({
    required this.lotId,
    required this.scanCode,
    required this.storageId,
    required this.storageName,
  });

  factory PutawaySuggestion.fromJson(Map<String, dynamic> json) => PutawaySuggestion(
        lotId: (json['lotId'] as num).toInt(),
        scanCode: json['scanCode'] as String,
        storageId: (json['storageId'] as num).toInt(),
        storageName: json['storageName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'lotId': lotId,
        'scanCode': scanCode,
        'storageId': storageId,
        'storageName': storageName,
      };
}

class QcInspection {
  /// The QUALITY_REJECT adjustment a failed REJECT rule made
  final int? adjustmentId;
  final bool hasPhoto;
  final int? holdId;
  final int id;
  final DateTime inspectedAt;
  final int inspectedBy;
  final String? inspectedByName;
  final int lotId;
  final String? lotScanCode;
  final String? note;
  final int? qcRuleId;
  /// PASS or FAIL
  final String result;
  final List<CheckResult> results;
  final int sampleQty;
  final String sku;
  final int warehouseId;

  const QcInspection({
    this.adjustmentId,
    required this.hasPhoto,
    this.holdId,
    required this.id,
    required this.inspectedAt,
    required this.inspectedBy,
    this.inspectedByName,
    required this.lotId,
    this.lotScanCode,
    this.note,
    this.qcRuleId,
    required this.result,
    required this.results,
    required this.sampleQty,
    required this.sku,
    required this.warehouseId,
  });

  factory QcInspection.fromJson(Map<String, dynamic> json) => QcInspection(
        adjustmentId: json['adjustmentId'] == null ? null : (json['adjustmentId'] as num).toInt(),
        hasPhoto: json['hasPhoto'] as bool,
        holdId: json['holdId'] == null ? null : (json['holdId'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        inspectedAt: DateTime.parse(json['inspectedAt'] as String),
        inspectedBy: (json['inspectedBy'] as num).toInt(),
        inspectedByName: json['inspectedByName'] == null ? null : json['inspectedByName'] as String,
        lotId: (json['lotId'] as num).toInt(),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        note: json['note'] == null ? null : json['note'] as String,
        qcRuleId: json['qcRuleId'] == null ? null : (json['qcRuleId'] as num).toInt(),
        result: json['result'] as String,
        results: (json['results'] as List<dynamic>).map((e) => CheckResult.fromJson(e as Map<String, dynamic>)).toList(),
        sampleQty: (json['sampleQty'] as num).toInt(),
        sku: json['sku'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (adjustmentId != null) 'adjustmentId': adjustmentId,
        'hasPhoto': hasPhoto,
        if (holdId != null) 'holdId': holdId,
        'id': id,
        'inspectedAt': inspectedAt.toUtc().toIso8601String(),
        'inspectedBy': inspectedBy,
        if (inspectedByName != null) 'inspectedByName': inspectedByName,
        'lotId': lotId,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        if (note != null) 'note': note,
        if (qcRuleId != null) 'qcRuleId': qcRuleId,
        'result': result,
        'results': results.map((e) => e.toJson()).toList(),
        'sampleQty': sampleQty,
        'sku': sku,
        'warehouseId': warehouseId,
      };
}

/// A lot waiting for its QC inspection.
class QcPending {
  final List<String> checklist;
  final int holdId;
  final String? itemName;
  final int lotId;
  final String? lotScanCode;
  /// HOLD or REJECT
  final String onFail;
  /// Waiting longer than `qc_overdue_hours`
  final bool overdue;
  final int? palletId;
  final String? palletScanCode;
  final int qty;
  final int? ruleId;
  final String? ruleName;
  /// Units to inspect
  final int sampleQty;
  final String sku;
  final String? storageName;
  final DateTime waitingSince;
  final int warehouseId;

  const QcPending({
    required this.checklist,
    required this.holdId,
    this.itemName,
    required this.lotId,
    this.lotScanCode,
    required this.onFail,
    required this.overdue,
    this.palletId,
    this.palletScanCode,
    required this.qty,
    this.ruleId,
    this.ruleName,
    required this.sampleQty,
    required this.sku,
    this.storageName,
    required this.waitingSince,
    required this.warehouseId,
  });

  factory QcPending.fromJson(Map<String, dynamic> json) => QcPending(
        checklist: (json['checklist'] as List<dynamic>).map((e) => e as String).toList(),
        holdId: (json['holdId'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lotId: (json['lotId'] as num).toInt(),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        onFail: json['onFail'] as String,
        overdue: json['overdue'] as bool,
        palletId: json['palletId'] == null ? null : (json['palletId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
        ruleId: json['ruleId'] == null ? null : (json['ruleId'] as num).toInt(),
        ruleName: json['ruleName'] == null ? null : json['ruleName'] as String,
        sampleQty: (json['sampleQty'] as num).toInt(),
        sku: json['sku'] as String,
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
        waitingSince: DateTime.parse(json['waitingSince'] as String),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'checklist': checklist,
        'holdId': holdId,
        if (itemName != null) 'itemName': itemName,
        'lotId': lotId,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        'onFail': onFail,
        'overdue': overdue,
        if (palletId != null) 'palletId': palletId,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'qty': qty,
        if (ruleId != null) 'ruleId': ruleId,
        if (ruleName != null) 'ruleName': ruleName,
        'sampleQty': sampleQty,
        'sku': sku,
        if (storageName != null) 'storageName': storageName,
        'waitingSince': waitingSince.toUtc().toIso8601String(),
        'warehouseId': warehouseId,
      };
}

class QcRule {
  final bool? active;
  /// What the inspector checks, one line each
  final List<String>? checklist;
  /// RECEIPT (inspect on receipt, the default) or RETURN (the checklist of a return's
  /// disposition, design.md §18.2)
  final String? context;
  final int? id;
  final String name;
  /// HOLD: a failed lot stays held (QC_FAILED). REJECT: it is removed with a QUALITY_REJECT adjustment.
  final String? onFail;
  /// ...or this percentage of the lot (at least 1 unit)
  final int? samplePct;
  /// Inspect this many units...
  final int? sampleQty;
  /// SKU, VENDOR (the item's preferred vendor) or ALL
  final String scopeType;
  final String? sku;
  /// A company id
  final int? vendorId;
  final String? vendorName;
  /// 0 = every warehouse
  final int? warehouseId;

  const QcRule({
    this.active,
    this.checklist,
    this.context,
    this.id,
    required this.name,
    this.onFail,
    this.samplePct,
    this.sampleQty,
    required this.scopeType,
    this.sku,
    this.vendorId,
    this.vendorName,
    this.warehouseId,
  });

  factory QcRule.fromJson(Map<String, dynamic> json) => QcRule(
        active: json['active'] == null ? null : json['active'] as bool,
        checklist: json['checklist'] == null ? null : (json['checklist'] as List<dynamic>).map((e) => e as String).toList(),
        context: json['context'] == null ? null : json['context'] as String,
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        name: json['name'] as String,
        onFail: json['onFail'] == null ? null : json['onFail'] as String,
        samplePct: json['samplePct'] == null ? null : (json['samplePct'] as num).toInt(),
        sampleQty: json['sampleQty'] == null ? null : (json['sampleQty'] as num).toInt(),
        scopeType: json['scopeType'] as String,
        sku: json['sku'] == null ? null : json['sku'] as String,
        vendorId: json['vendorId'] == null ? null : (json['vendorId'] as num).toInt(),
        vendorName: json['vendorName'] == null ? null : json['vendorName'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (checklist != null) 'checklist': checklist,
        if (context != null) 'context': context,
        if (id != null) 'id': id,
        'name': name,
        if (onFail != null) 'onFail': onFail,
        if (samplePct != null) 'samplePct': samplePct,
        if (sampleQty != null) 'sampleQty': sampleQty,
        'scopeType': scopeType,
        if (sku != null) 'sku': sku,
        if (vendorId != null) 'vendorId': vendorId,
        if (vendorName != null) 'vendorName': vendorName,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// A carrier service's price for the parcel.
class Rate {
  final String carrier;
  final String currency;
  final DateTime? deliveryDate;
  final int? deliveryDays;
  /// The provider's rate id; buy a label with it
  final String id;
  final double rate;
  final String service;

  const Rate({
    required this.carrier,
    required this.currency,
    this.deliveryDate,
    this.deliveryDays,
    required this.id,
    required this.rate,
    required this.service,
  });

  factory Rate.fromJson(Map<String, dynamic> json) => Rate(
        carrier: json['carrier'] as String,
        currency: json['currency'] as String,
        deliveryDate: json['deliveryDate'] == null ? null : DateTime.parse(json['deliveryDate'] as String),
        deliveryDays: json['deliveryDays'] == null ? null : (json['deliveryDays'] as num).toInt(),
        id: json['id'] as String,
        rate: (json['rate'] as num).toDouble(),
        service: json['service'] as String,
      );

  Map<String, dynamic> toJson() => {
        'carrier': carrier,
        'currency': currency,
        if (deliveryDate != null) 'deliveryDate': deliveryDate?.toUtc().toIso8601String(),
        if (deliveryDays != null) 'deliveryDays': deliveryDays,
        'id': id,
        'rate': rate,
        'service': service,
      };
}

/// A quoted rate and how it fits the order.
class RateOption {
  final String carrier;
  final String currency;
  final DateTime? deliveryDate;
  final int? deliveryDays;
  /// The provider's rate id; buy a label with it
  final String id;
  /// The order's service level, if it names one, is this service
  final bool matchesService;
  /// Null when the order has no requested delivery date, or the carrier gives no date
  final bool? meetsDate;
  final double rate;
  final String service;

  const RateOption({
    required this.carrier,
    required this.currency,
    this.deliveryDate,
    this.deliveryDays,
    required this.id,
    required this.matchesService,
    this.meetsDate,
    required this.rate,
    required this.service,
  });

  factory RateOption.fromJson(Map<String, dynamic> json) => RateOption(
        carrier: json['carrier'] as String,
        currency: json['currency'] as String,
        deliveryDate: json['deliveryDate'] == null ? null : DateTime.parse(json['deliveryDate'] as String),
        deliveryDays: json['deliveryDays'] == null ? null : (json['deliveryDays'] as num).toInt(),
        id: json['id'] as String,
        matchesService: json['matchesService'] as bool,
        meetsDate: json['meetsDate'] == null ? null : json['meetsDate'] as bool,
        rate: (json['rate'] as num).toDouble(),
        service: json['service'] as String,
      );

  Map<String, dynamic> toJson() => {
        'carrier': carrier,
        'currency': currency,
        if (deliveryDate != null) 'deliveryDate': deliveryDate?.toUtc().toIso8601String(),
        if (deliveryDays != null) 'deliveryDays': deliveryDays,
        'id': id,
        'matchesService': matchesService,
        if (meetsDate != null) 'meetsDate': meetsDate,
        'rate': rate,
        'service': service,
      };
}

/// Rates for a closed carton.
class RateQuote {
  final AddressCheck address;
  final int cartonId;
  /// Why the recommendation can't do what the order asks
  final String? note;
  /// The quote; buy a label with one of its rates
  final int parcelShipmentId;
  /// Cheapest first
  final List<RateOption> rates;
  final String? recommendedRateId;
  final DateTime? requestedDeliveryDate;
  final String? serviceLevel;

  const RateQuote({
    required this.address,
    required this.cartonId,
    this.note,
    required this.parcelShipmentId,
    required this.rates,
    this.recommendedRateId,
    this.requestedDeliveryDate,
    this.serviceLevel,
  });

  factory RateQuote.fromJson(Map<String, dynamic> json) => RateQuote(
        address: AddressCheck.fromJson(json['address'] as Map<String, dynamic>),
        cartonId: (json['cartonId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        parcelShipmentId: (json['parcelShipmentId'] as num).toInt(),
        rates: (json['rates'] as List<dynamic>).map((e) => RateOption.fromJson(e as Map<String, dynamic>)).toList(),
        recommendedRateId: json['recommendedRateId'] == null ? null : json['recommendedRateId'] as String,
        requestedDeliveryDate: json['requestedDeliveryDate'] == null ? null : DateTime.parse(json['requestedDeliveryDate'] as String),
        serviceLevel: json['serviceLevel'] == null ? null : json['serviceLevel'] as String,
      );

  Map<String, dynamic> toJson() => {
        'address': address.toJson(),
        'cartonId': cartonId,
        if (note != null) 'note': note,
        'parcelShipmentId': parcelShipmentId,
        'rates': rates.map((e) => e.toJson()).toList(),
        if (recommendedRateId != null) 'recommendedRateId': recommendedRateId,
        if (requestedDeliveryDate != null) 'requestedDeliveryDate': requestedDeliveryDate?.toUtc().toIso8601String(),
        if (serviceLevel != null) 'serviceLevel': serviceLevel,
      };
}

class Recall {
  final String? closeNote;
  final DateTime? closedAt;
  final String? closedByName;
  final DateTime? createdAt;
  final List<RecallCustomer> customers;
  /// What recalled stock becomes: QUARANTINE, RETURN_TO_VENDOR or DISPOSE
  final String disposition;
  final String? externalRef;
  final int id;
  final String? itemName;
  final String? note;
  final DateTime? openedAt;
  final String? openedByName;
  final Progress? progress;
  final String reason;
  /// RCL-00001
  final String recallNumber;
  final List<RecallScope> scopes;
  /// CLASS_I, CLASS_II, CLASS_III or WITHDRAWAL
  final String severity;
  final String sku;
  /// VENDOR, REGULATOR or INTERNAL
  final String source;
  /// DRAFT, ACTIVE, RECOVERING or CLOSED
  final String status;
  /// 0 = every warehouse
  final int warehouseId;

  const Recall({
    this.closeNote,
    this.closedAt,
    this.closedByName,
    this.createdAt,
    required this.customers,
    required this.disposition,
    this.externalRef,
    required this.id,
    this.itemName,
    this.note,
    this.openedAt,
    this.openedByName,
    this.progress,
    required this.reason,
    required this.recallNumber,
    required this.scopes,
    required this.severity,
    required this.sku,
    required this.source,
    required this.status,
    required this.warehouseId,
  });

  factory Recall.fromJson(Map<String, dynamic> json) => Recall(
        closeNote: json['closeNote'] == null ? null : json['closeNote'] as String,
        closedAt: json['closedAt'] == null ? null : DateTime.parse(json['closedAt'] as String),
        closedByName: json['closedByName'] == null ? null : json['closedByName'] as String,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        customers: (json['customers'] as List<dynamic>).map((e) => RecallCustomer.fromJson(e as Map<String, dynamic>)).toList(),
        disposition: json['disposition'] as String,
        externalRef: json['externalRef'] == null ? null : json['externalRef'] as String,
        id: (json['id'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        note: json['note'] == null ? null : json['note'] as String,
        openedAt: json['openedAt'] == null ? null : DateTime.parse(json['openedAt'] as String),
        openedByName: json['openedByName'] == null ? null : json['openedByName'] as String,
        progress: json['progress'] == null ? null : Progress.fromJson(json['progress'] as Map<String, dynamic>),
        reason: json['reason'] as String,
        recallNumber: json['recallNumber'] as String,
        scopes: (json['scopes'] as List<dynamic>).map((e) => RecallScope.fromJson(e as Map<String, dynamic>)).toList(),
        severity: json['severity'] as String,
        sku: json['sku'] as String,
        source: json['source'] as String,
        status: json['status'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (closeNote != null) 'closeNote': closeNote,
        if (closedAt != null) 'closedAt': closedAt?.toUtc().toIso8601String(),
        if (closedByName != null) 'closedByName': closedByName,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        'customers': customers.map((e) => e.toJson()).toList(),
        'disposition': disposition,
        if (externalRef != null) 'externalRef': externalRef,
        'id': id,
        if (itemName != null) 'itemName': itemName,
        if (note != null) 'note': note,
        if (openedAt != null) 'openedAt': openedAt?.toUtc().toIso8601String(),
        if (openedByName != null) 'openedByName': openedByName,
        if (progress != null) 'progress': progress?.toJson(),
        'reason': reason,
        'recallNumber': recallNumber,
        'scopes': scopes.map((e) => e.toJson()).toList(),
        'severity': severity,
        'sku': sku,
        'source': source,
        'status': status,
        'warehouseId': warehouseId,
      };
}

/// A customer line of a recall: what an order line received, and what came back.
class RecallCustomer {
  final int? customerId;
  final String? customerName;
  final int id;
  final String? note;
  final DateTime? notifiedAt;
  final int? orderId;
  final int? orderLineId;
  final String? orderNumber;
  final int qtyRecovered;
  final int qtyShipped;
  final int? rmaId;
  final String? rmaNumber;
  /// TO_NOTIFY, NOTIFIED, RECOVERED or WRITTEN_OFF
  final String status;

  const RecallCustomer({
    this.customerId,
    this.customerName,
    required this.id,
    this.note,
    this.notifiedAt,
    this.orderId,
    this.orderLineId,
    this.orderNumber,
    required this.qtyRecovered,
    required this.qtyShipped,
    this.rmaId,
    this.rmaNumber,
    required this.status,
  });

  factory RecallCustomer.fromJson(Map<String, dynamic> json) => RecallCustomer(
        customerId: json['customerId'] == null ? null : (json['customerId'] as num).toInt(),
        customerName: json['customerName'] == null ? null : json['customerName'] as String,
        id: (json['id'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        notifiedAt: json['notifiedAt'] == null ? null : DateTime.parse(json['notifiedAt'] as String),
        orderId: json['orderId'] == null ? null : (json['orderId'] as num).toInt(),
        orderLineId: json['orderLineId'] == null ? null : (json['orderLineId'] as num).toInt(),
        orderNumber: json['orderNumber'] == null ? null : json['orderNumber'] as String,
        qtyRecovered: (json['qtyRecovered'] as num).toInt(),
        qtyShipped: (json['qtyShipped'] as num).toInt(),
        rmaId: json['rmaId'] == null ? null : (json['rmaId'] as num).toInt(),
        rmaNumber: json['rmaNumber'] == null ? null : json['rmaNumber'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (customerId != null) 'customerId': customerId,
        if (customerName != null) 'customerName': customerName,
        'id': id,
        if (note != null) 'note': note,
        if (notifiedAt != null) 'notifiedAt': notifiedAt?.toUtc().toIso8601String(),
        if (orderId != null) 'orderId': orderId,
        if (orderLineId != null) 'orderLineId': orderLineId,
        if (orderNumber != null) 'orderNumber': orderNumber,
        'qtyRecovered': qtyRecovered,
        'qtyShipped': qtyShipped,
        if (rmaId != null) 'rmaId': rmaId,
        if (rmaNumber != null) 'rmaNumber': rmaNumber,
        'status': status,
      };
}

/// A customer line's follow-up (`PUT /recalls/{id}/customers/{lineId}`).
class RecallCustomerDto {
  final String? note;
  /// They were told
  final bool? notified;
  /// What's left with them won't come back
  final bool? writtenOff;

  const RecallCustomerDto({
    this.note,
    this.notified,
    this.writtenOff,
  });

  factory RecallCustomerDto.fromJson(Map<String, dynamic> json) => RecallCustomerDto(
        note: json['note'] == null ? null : json['note'] as String,
        notified: json['notified'] == null ? null : json['notified'] as bool,
        writtenOff: json['writtenOff'] == null ? null : json['writtenOff'] as bool,
      );

  Map<String, dynamic> toJson() => {
        if (note != null) 'note': note,
        if (notified != null) 'notified': notified,
        if (writtenOff != null) 'writtenOff': writtenOff,
      };
}

/// A new or changed recall (`POST /recalls`, `PUT /recalls/{id}` while DRAFT).
class RecallDto {
  /// QUARANTINE (the default), RETURN_TO_VENDOR or DISPOSE
  final String? disposition;
  final String? externalRef;
  final String? note;
  final String reason;
  final List<RecallScope> scopes;
  final String severity;
  final String sku;
  final String source;
  /// One warehouse, or 0 / absent for every warehouse
  final int? warehouseId;

  const RecallDto({
    this.disposition,
    this.externalRef,
    this.note,
    required this.reason,
    required this.scopes,
    required this.severity,
    required this.sku,
    required this.source,
    this.warehouseId,
  });

  factory RecallDto.fromJson(Map<String, dynamic> json) => RecallDto(
        disposition: json['disposition'] == null ? null : json['disposition'] as String,
        externalRef: json['externalRef'] == null ? null : json['externalRef'] as String,
        note: json['note'] == null ? null : json['note'] as String,
        reason: json['reason'] as String,
        scopes: (json['scopes'] as List<dynamic>).map((e) => RecallScope.fromJson(e as Map<String, dynamic>)).toList(),
        severity: json['severity'] as String,
        sku: json['sku'] as String,
        source: json['source'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (disposition != null) 'disposition': disposition,
        if (externalRef != null) 'externalRef': externalRef,
        if (note != null) 'note': note,
        'reason': reason,
        'scopes': scopes.map((e) => e.toJson()).toList(),
        'severity': severity,
        'sku': sku,
        'source': source,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// One part of what a recall covers.
class RecallScope {
  /// BEST_BY and RECEIVED: YYYY-MM-DD, both included
  final String? dateFrom;
  final String? dateTo;
  final int? id;
  /// LOT_CODES, BEST_BY, RECEIVED or SERIALS
  final String scopeType;
  /// LOT_CODES and SERIALS: the codes
  final List<String>? values;

  const RecallScope({
    this.dateFrom,
    this.dateTo,
    this.id,
    required this.scopeType,
    this.values,
  });

  factory RecallScope.fromJson(Map<String, dynamic> json) => RecallScope(
        dateFrom: json['dateFrom'] == null ? null : json['dateFrom'] as String,
        dateTo: json['dateTo'] == null ? null : json['dateTo'] as String,
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        scopeType: json['scopeType'] as String,
        values: json['values'] == null ? null : (json['values'] as List<dynamic>).map((e) => e as String).toList(),
      );

  Map<String, dynamic> toJson() => {
        if (dateFrom != null) 'dateFrom': dateFrom,
        if (dateTo != null) 'dateTo': dateTo,
        if (id != null) 'id': id,
        'scopeType': scopeType,
        if (values != null) 'values': values,
      };
}

/// A status change (`PUT /recalls/{id}/status`): ACTIVE (activates a draft) or CLOSED.
class RecallStatusDto {
  /// CLOSED with customer lines still open: close anyway (needs a note)
  final bool? force;
  final String? note;
  final String status;

  const RecallStatusDto({
    this.force,
    this.note,
    required this.status,
  });

  factory RecallStatusDto.fromJson(Map<String, dynamic> json) => RecallStatusDto(
        force: json['force'] == null ? null : json['force'] as bool,
        note: json['note'] == null ? null : json['note'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (force != null) 'force': force,
        if (note != null) 'note': note,
        'status': status,
      };
}

/// A return receipt (`POST /rmas/{id}/receipts`). Floor work.
class ReceiptDto {
  final List<ReceiptLineDto> lines;

  const ReceiptDto({
    required this.lines,
  });

  factory ReceiptDto.fromJson(Map<String, dynamic> json) => ReceiptDto(
        lines: (json['lines'] as List<dynamic>).map((e) => ReceiptLineDto.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'lines': lines.map((e) => e.toJson()).toList(),
      };
}

/// One line of a return receipt.
class ReceiptLineDto {
  /// SEALED, OPENED or DAMAGED
  final String condition;
  /// The lot code on the units: chooses the lot they shipped from when several did
  final String? lotCode;
  final int qty;
  final int rmaLineId;
  /// One per unit, for serial-tracked items
  final List<String>? serials;
  /// A RETURNS or QUARANTINE location to put it in now (else it waits on its pallet)
  final String? toStorageScanCode;
  /// The unit `qty` is in (the base unit when left out)
  final String? uom;

  const ReceiptLineDto({
    required this.condition,
    this.lotCode,
    required this.qty,
    required this.rmaLineId,
    this.serials,
    this.toStorageScanCode,
    this.uom,
  });

  factory ReceiptLineDto.fromJson(Map<String, dynamic> json) => ReceiptLineDto(
        condition: json['condition'] as String,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        qty: (json['qty'] as num).toInt(),
        rmaLineId: (json['rmaLineId'] as num).toInt(),
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        toStorageScanCode: json['toStorageScanCode'] == null ? null : json['toStorageScanCode'] as String,
        uom: json['uom'] == null ? null : json['uom'] as String,
      );

  Map<String, dynamic> toJson() => {
        'condition': condition,
        if (lotCode != null) 'lotCode': lotCode,
        'qty': qty,
        'rmaLineId': rmaLineId,
        if (serials != null) 'serials': serials,
        if (toStorageScanCode != null) 'toStorageScanCode': toStorageScanCode,
        if (uom != null) 'uom': uom,
      };
}

/// A receiving load's receipt report.
class ReceiptReport {
  final DateTime? acknowledgedAt;
  final DateTime? arrivedAt;
  final String? carrierName;
  final DateTime? completedAt;
  /// Why the email was skipped, or the last error
  final String? emailNote;
  /// NONE, PENDING, SENT, FAILED or SKIPPED
  final String emailStatus;
  final List<ReportExtra> extras;
  final int id;
  final List<ReportLine> lines;
  final int loadId;
  final String? note;
  final List<ReportPhoto> photos;
  final String referenceNumber;
  final int schemaVersion;
  final DateTime? sentAt;
  final String? sentTo;
  /// OPEN, SENT or ACKNOWLEDGED
  final String status;
  final Totals totals;
  final int? vendorCompanyId;
  final String? vendorName;
  final int warehouseId;
  final String? warehouseName;

  const ReceiptReport({
    this.acknowledgedAt,
    this.arrivedAt,
    this.carrierName,
    this.completedAt,
    this.emailNote,
    required this.emailStatus,
    required this.extras,
    required this.id,
    required this.lines,
    required this.loadId,
    this.note,
    required this.photos,
    required this.referenceNumber,
    required this.schemaVersion,
    this.sentAt,
    this.sentTo,
    required this.status,
    required this.totals,
    this.vendorCompanyId,
    this.vendorName,
    required this.warehouseId,
    this.warehouseName,
  });

  factory ReceiptReport.fromJson(Map<String, dynamic> json) => ReceiptReport(
        acknowledgedAt: json['acknowledgedAt'] == null ? null : DateTime.parse(json['acknowledgedAt'] as String),
        arrivedAt: json['arrivedAt'] == null ? null : DateTime.parse(json['arrivedAt'] as String),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        completedAt: json['completedAt'] == null ? null : DateTime.parse(json['completedAt'] as String),
        emailNote: json['emailNote'] == null ? null : json['emailNote'] as String,
        emailStatus: json['emailStatus'] as String,
        extras: (json['extras'] as List<dynamic>).map((e) => ReportExtra.fromJson(e as Map<String, dynamic>)).toList(),
        id: (json['id'] as num).toInt(),
        lines: (json['lines'] as List<dynamic>).map((e) => ReportLine.fromJson(e as Map<String, dynamic>)).toList(),
        loadId: (json['loadId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        photos: (json['photos'] as List<dynamic>).map((e) => ReportPhoto.fromJson(e as Map<String, dynamic>)).toList(),
        referenceNumber: json['referenceNumber'] as String,
        schemaVersion: (json['schemaVersion'] as num).toInt(),
        sentAt: json['sentAt'] == null ? null : DateTime.parse(json['sentAt'] as String),
        sentTo: json['sentTo'] == null ? null : json['sentTo'] as String,
        status: json['status'] as String,
        totals: Totals.fromJson(json['totals'] as Map<String, dynamic>),
        vendorCompanyId: json['vendorCompanyId'] == null ? null : (json['vendorCompanyId'] as num).toInt(),
        vendorName: json['vendorName'] == null ? null : json['vendorName'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
        warehouseName: json['warehouseName'] == null ? null : json['warehouseName'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (acknowledgedAt != null) 'acknowledgedAt': acknowledgedAt?.toUtc().toIso8601String(),
        if (arrivedAt != null) 'arrivedAt': arrivedAt?.toUtc().toIso8601String(),
        if (carrierName != null) 'carrierName': carrierName,
        if (completedAt != null) 'completedAt': completedAt?.toUtc().toIso8601String(),
        if (emailNote != null) 'emailNote': emailNote,
        'emailStatus': emailStatus,
        'extras': extras.map((e) => e.toJson()).toList(),
        'id': id,
        'lines': lines.map((e) => e.toJson()).toList(),
        'loadId': loadId,
        if (note != null) 'note': note,
        'photos': photos.map((e) => e.toJson()).toList(),
        'referenceNumber': referenceNumber,
        'schemaVersion': schemaVersion,
        if (sentAt != null) 'sentAt': sentAt?.toUtc().toIso8601String(),
        if (sentTo != null) 'sentTo': sentTo,
        'status': status,
        'totals': totals.toJson(),
        if (vendorCompanyId != null) 'vendorCompanyId': vendorCompanyId,
        if (vendorName != null) 'vendorName': vendorName,
        'warehouseId': warehouseId,
        if (warehouseName != null) 'warehouseName': warehouseName,
      };
}

/// A receipt report without its lines.
class ReceiptReportSummary {
  final DateTime? completedAt;
  final bool discrepancy;
  final String emailStatus;
  final int id;
  final int lines;
  final int linesAsExpected;
  final int loadId;
  final String referenceNumber;
  final DateTime? sentAt;
  final String status;
  final int unitsDamaged;
  final int unitsExpected;
  final int unitsExtra;
  final int unitsOver;
  final int unitsReceived;
  final int unitsShort;
  final int? vendorCompanyId;
  final String? vendorName;
  final int warehouseId;

  const ReceiptReportSummary({
    this.completedAt,
    required this.discrepancy,
    required this.emailStatus,
    required this.id,
    required this.lines,
    required this.linesAsExpected,
    required this.loadId,
    required this.referenceNumber,
    this.sentAt,
    required this.status,
    required this.unitsDamaged,
    required this.unitsExpected,
    required this.unitsExtra,
    required this.unitsOver,
    required this.unitsReceived,
    required this.unitsShort,
    this.vendorCompanyId,
    this.vendorName,
    required this.warehouseId,
  });

  factory ReceiptReportSummary.fromJson(Map<String, dynamic> json) => ReceiptReportSummary(
        completedAt: json['completedAt'] == null ? null : DateTime.parse(json['completedAt'] as String),
        discrepancy: json['discrepancy'] as bool,
        emailStatus: json['emailStatus'] as String,
        id: (json['id'] as num).toInt(),
        lines: (json['lines'] as num).toInt(),
        linesAsExpected: (json['linesAsExpected'] as num).toInt(),
        loadId: (json['loadId'] as num).toInt(),
        referenceNumber: json['referenceNumber'] as String,
        sentAt: json['sentAt'] == null ? null : DateTime.parse(json['sentAt'] as String),
        status: json['status'] as String,
        unitsDamaged: (json['unitsDamaged'] as num).toInt(),
        unitsExpected: (json['unitsExpected'] as num).toInt(),
        unitsExtra: (json['unitsExtra'] as num).toInt(),
        unitsOver: (json['unitsOver'] as num).toInt(),
        unitsReceived: (json['unitsReceived'] as num).toInt(),
        unitsShort: (json['unitsShort'] as num).toInt(),
        vendorCompanyId: json['vendorCompanyId'] == null ? null : (json['vendorCompanyId'] as num).toInt(),
        vendorName: json['vendorName'] == null ? null : json['vendorName'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (completedAt != null) 'completedAt': completedAt?.toUtc().toIso8601String(),
        'discrepancy': discrepancy,
        'emailStatus': emailStatus,
        'id': id,
        'lines': lines,
        'linesAsExpected': linesAsExpected,
        'loadId': loadId,
        'referenceNumber': referenceNumber,
        if (sentAt != null) 'sentAt': sentAt?.toUtc().toIso8601String(),
        'status': status,
        'unitsDamaged': unitsDamaged,
        'unitsExpected': unitsExpected,
        'unitsExtra': unitsExtra,
        'unitsOver': unitsOver,
        'unitsReceived': unitsReceived,
        'unitsShort': unitsShort,
        if (vendorCompanyId != null) 'vendorCompanyId': vendorCompanyId,
        if (vendorName != null) 'vendorName': vendorName,
        'warehouseId': warehouseId,
      };
}

/// What a receipt did.
class ReceiptResult {
  /// The receipts made now
  final List<int> receiptIds;
  final Rma rma;

  const ReceiptResult({
    required this.receiptIds,
    required this.rma,
  });

  factory ReceiptResult.fromJson(Map<String, dynamic> json) => ReceiptResult(
        receiptIds: (json['receiptIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        rma: Rma.fromJson(json['rma'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'receiptIds': receiptIds,
        'rma': rma.toJson(),
      };
}

/// What a pallet's receipt counted, lot by lot. Lots left out are received as expected.
class ReceiveDto {
  final List<LotCountDto>? lots;

  const ReceiveDto({
    this.lots,
  });

  factory ReceiveDto.fromJson(Map<String, dynamic> json) => ReceiveDto(
        lots: json['lots'] == null ? null : (json['lots'] as List<dynamic>).map((e) => LotCountDto.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        if (lots != null) 'lots': lots?.map((e) => e.toJson()).toList(),
      };
}

class RecentException {
  final int code;
  final DateTime? createdAt;
  final int id;
  final int level;
  final String message;
  final int warehouseId;

  const RecentException({
    required this.code,
    this.createdAt,
    required this.id,
    required this.level,
    required this.message,
    required this.warehouseId,
  });

  factory RecentException.fromJson(Map<String, dynamic> json) => RecentException(
        code: (json['code'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        id: (json['id'] as num).toInt(),
        level: (json['level'] as num).toInt(),
        message: json['message'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'code': code,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        'id': id,
        'level': level,
        'message': message,
        'warehouseId': warehouseId,
      };
}

/// A handheld or other API client sends its refresh token in the body; the web app's is a cookie.
class RefreshDto {
  final String? refreshToken;

  const RefreshDto({
    this.refreshToken,
  });

  factory RefreshDto.fromJson(Map<String, dynamic> json) => RefreshDto(
        refreshToken: json['refreshToken'] == null ? null : json['refreshToken'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (refreshToken != null) 'refreshToken': refreshToken,
      };
}

/// Finishing a refurbish (`PUT /returns/refurbish/{lotId}/complete`).
class RefurbishDoneDto {
  final String? note;
  /// RESTOCK, DISPOSE or RETURN_TO_VENDOR
  final String outcome;
  final int? vendorId;

  const RefurbishDoneDto({
    this.note,
    required this.outcome,
    this.vendorId,
  });

  factory RefurbishDoneDto.fromJson(Map<String, dynamic> json) => RefurbishDoneDto(
        note: json['note'] == null ? null : json['note'] as String,
        outcome: json['outcome'] as String,
        vendorId: json['vendorId'] == null ? null : (json['vendorId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (note != null) 'note': note,
        'outcome': outcome,
        if (vendorId != null) 'vendorId': vendorId,
      };
}

/// Registering serials on a FULL item's lot: EXPECTED on an incoming lot, else IN_STOCK.
class RegisterSerialsDto {
  final int lotId;
  final List<String> serials;

  const RegisterSerialsDto({
    required this.lotId,
    required this.serials,
  });

  factory RegisterSerialsDto.fromJson(Map<String, dynamic> json) => RegisterSerialsDto(
        lotId: (json['lotId'] as num).toInt(),
        serials: (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
      );

  Map<String, dynamic> toJson() => {
        'lotId': lotId,
        'serials': serials,
      };
}

class RegisterUserDto {
  final String email;
  final String firstName;
  final String lastName;
  final String password;
  final String username;

  const RegisterUserDto({
    required this.email,
    required this.firstName,
    required this.lastName,
    required this.password,
    required this.username,
  });

  factory RegisterUserDto.fromJson(Map<String, dynamic> json) => RegisterUserDto(
        email: json['email'] as String,
        firstName: json['firstName'] as String,
        lastName: json['lastName'] as String,
        password: json['password'] as String,
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        'email': email,
        'firstName': firstName,
        'lastName': lastName,
        'password': password,
        'username': username,
      };
}

class Registered {
  final int registered;

  const Registered({
    required this.registered,
  });

  factory Registered.fromJson(Map<String, dynamic> json) => Registered(
        registered: (json['registered'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'registered': registered,
      };
}

class ReleaseDto {
  final String? note;

  const ReleaseDto({
    this.note,
  });

  factory ReleaseDto.fromJson(Map<String, dynamic> json) => ReleaseDto(
        note: json['note'] == null ? null : json['note'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (note != null) 'note': note,
      };
}

class ReleasedWave {
  /// What couldn't be allocated
  final List<Shortage> shortages;
  final WaveDetail wave;

  const ReleasedWave({
    required this.shortages,
    required this.wave,
  });

  factory ReleasedWave.fromJson(Map<String, dynamic> json) => ReleasedWave(
        shortages: (json['shortages'] as List<dynamic>).map((e) => Shortage.fromJson(e as Map<String, dynamic>)).toList(),
        wave: WaveDetail.fromJson(json['wave'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'shortages': shortages.map((e) => e.toJson()).toList(),
        'wave': wave.toJson(),
      };
}

/// What a replenishment run did.
class ReplenishmentRun {
  /// REPLENISH tasks created
  final List<int> created;
  /// Faces below min with no reserve stock to refill them
  final List<PickFace> noReserve;

  const ReplenishmentRun({
    required this.created,
    required this.noReserve,
  });

  factory ReplenishmentRun.fromJson(Map<String, dynamic> json) => ReplenishmentRun(
        created: (json['created'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        noReserve: (json['noReserve'] as List<dynamic>).map((e) => PickFace.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'created': created,
        'noReserve': noReserve.map((e) => e.toJson()).toList(),
      };
}

class ReportColumn {
  final String key;
  /// text, int, number, money, percent (0–100), fraction (0–1), date, datetime or bool
  final String kind;
  final String label;

  const ReportColumn({
    required this.key,
    required this.kind,
    required this.label,
  });

  factory ReportColumn.fromJson(Map<String, dynamic> json) => ReportColumn(
        key: json['key'] as String,
        kind: json['kind'] as String,
        label: json['label'] as String,
      );

  Map<String, dynamic> toJson() => {
        'key': key,
        'kind': kind,
        'label': label,
      };
}

class ReportEmailDto {
  /// Where the vendor wants receipt reports, or null to use its contact email
  final String? receivingReportEmail;

  const ReportEmailDto({
    this.receivingReportEmail,
  });

  factory ReportEmailDto.fromJson(Map<String, dynamic> json) => ReportEmailDto(
        receivingReportEmail: json['receivingReportEmail'] == null ? null : json['receivingReportEmail'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (receivingReportEmail != null) 'receivingReportEmail': receivingReportEmail,
      };
}

/// Stock that arrived without being on the ASN.
class ReportExtra {
  final DateTime? bestBy;
  final String? itemName;
  final String? lotCode;
  final int lotId;
  final String? note;
  final int palletId;
  final String palletScanCode;
  final int qty;
  final String sku;

  const ReportExtra({
    this.bestBy,
    this.itemName,
    this.lotCode,
    required this.lotId,
    this.note,
    required this.palletId,
    required this.palletScanCode,
    required this.qty,
    required this.sku,
  });

  factory ReportExtra.fromJson(Map<String, dynamic> json) => ReportExtra(
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        palletId: (json['palletId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        if (itemName != null) 'itemName': itemName,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        if (note != null) 'note': note,
        'palletId': palletId,
        'palletScanCode': palletScanCode,
        'qty': qty,
        'sku': sku,
      };
}

/// A registered report, as the report library lists it.
class ReportInfo {
  final String category;
  final List<ReportColumn> columns;
  final String description;
  final String id;
  final String name;
  final List<ReportParam> params;
  final String? permission;

  const ReportInfo({
    required this.category,
    required this.columns,
    required this.description,
    required this.id,
    required this.name,
    required this.params,
    this.permission,
  });

  factory ReportInfo.fromJson(Map<String, dynamic> json) => ReportInfo(
        category: json['category'] as String,
        columns: (json['columns'] as List<dynamic>).map((e) => ReportColumn.fromJson(e as Map<String, dynamic>)).toList(),
        description: json['description'] as String,
        id: json['id'] as String,
        name: json['name'] as String,
        params: (json['params'] as List<dynamic>).map((e) => ReportParam.fromJson(e as Map<String, dynamic>)).toList(),
        permission: json['permission'] == null ? null : json['permission'] as String,
      );

  Map<String, dynamic> toJson() => {
        'category': category,
        'columns': columns.map((e) => e.toJson()).toList(),
        'description': description,
        'id': id,
        'name': name,
        'params': params.map((e) => e.toJson()).toList(),
        if (permission != null) 'permission': permission,
      };
}

/// One expected lot in the report.
class ReportLine {
  /// Within tolerance and nothing damaged
  final bool asExpected;
  final String? damageReason;
  final int damaged;
  final int? damagedLotId;
  final int expected;
  final String? itemName;
  final String? lotCode;
  final int lotId;
  /// The pallet never arrived
  final bool neverArrived;
  final String? note;
  final int over;
  final int palletId;
  final String palletScanCode;
  /// Good units received
  final int received;
  final int short;
  final String sku;

  const ReportLine({
    required this.asExpected,
    this.damageReason,
    required this.damaged,
    this.damagedLotId,
    required this.expected,
    this.itemName,
    this.lotCode,
    required this.lotId,
    required this.neverArrived,
    this.note,
    required this.over,
    required this.palletId,
    required this.palletScanCode,
    required this.received,
    required this.short,
    required this.sku,
  });

  factory ReportLine.fromJson(Map<String, dynamic> json) => ReportLine(
        asExpected: json['asExpected'] as bool,
        damageReason: json['damageReason'] == null ? null : json['damageReason'] as String,
        damaged: (json['damaged'] as num).toInt(),
        damagedLotId: json['damagedLotId'] == null ? null : (json['damagedLotId'] as num).toInt(),
        expected: (json['expected'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        neverArrived: json['neverArrived'] as bool,
        note: json['note'] == null ? null : json['note'] as String,
        over: (json['over'] as num).toInt(),
        palletId: (json['palletId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] as String,
        received: (json['received'] as num).toInt(),
        short: (json['short'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'asExpected': asExpected,
        if (damageReason != null) 'damageReason': damageReason,
        'damaged': damaged,
        if (damagedLotId != null) 'damagedLotId': damagedLotId,
        'expected': expected,
        if (itemName != null) 'itemName': itemName,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        'neverArrived': neverArrived,
        if (note != null) 'note': note,
        'over': over,
        'palletId': palletId,
        'palletScanCode': palletScanCode,
        'received': received,
        'short': short,
        'sku': sku,
      };
}

class ReportParam {
  /// A date, or a relative day such as today-29 or month_start
  final String default_;
  final String key;
  /// date, warehouse, select, bool or text
  final String kind;
  final String label;
  final List<String> options;
  final bool required;

  const ReportParam({
    required this.default_,
    required this.key,
    required this.kind,
    required this.label,
    required this.options,
    required this.required,
  });

  factory ReportParam.fromJson(Map<String, dynamic> json) => ReportParam(
        default_: json['default'] as String,
        key: json['key'] as String,
        kind: json['kind'] as String,
        label: json['label'] as String,
        options: (json['options'] as List<dynamic>).map((e) => e as String).toList(),
        required: json['required'] as bool,
      );

  Map<String, dynamic> toJson() => {
        'default': default_,
        'key': key,
        'kind': kind,
        'label': label,
        'options': options,
        'required': required,
      };
}

/// A pallet's photo: `GET /api/loads/{loadId}/receive/{palletId}/photo`.
class ReportPhoto {
  final int palletId;
  final String palletScanCode;

  const ReportPhoto({
    required this.palletId,
    required this.palletScanCode,
  });

  factory ReportPhoto.fromJson(Map<String, dynamic> json) => ReportPhoto(
        palletId: (json['palletId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'palletId': palletId,
        'palletScanCode': palletScanCode,
      };
}

/// Someone a schedule can be sent to: names only, never their email address.
class ReportRecipient {
  /// They may run the report (when one was asked about); otherwise they would be skipped
  final bool allowed;
  /// They have an email address to send to
  final bool hasEmail;
  final int id;
  final String name;

  const ReportRecipient({
    required this.allowed,
    required this.hasEmail,
    required this.id,
    required this.name,
  });

  factory ReportRecipient.fromJson(Map<String, dynamic> json) => ReportRecipient(
        allowed: json['allowed'] as bool,
        hasEmail: json['hasEmail'] as bool,
        id: (json['id'] as num).toInt(),
        name: json['name'] as String,
      );

  Map<String, dynamic> toJson() => {
        'allowed': allowed,
        'hasEmail': hasEmail,
        'id': id,
        'name': name,
      };
}

/// A report's rows (`GET /reports/{id}/run`).
class ReportResult {
  /// The columns shown, in order
  final List<ReportColumn> columns;
  final String name;
  /// The parameters it ran with, relative days worked out
  final dynamic params;
  final String report;
  /// Objects keyed by the column keys
  final List<dynamic> rows;
  final int total;

  const ReportResult({
    required this.columns,
    required this.name,
    this.params,
    required this.report,
    required this.rows,
    required this.total,
  });

  factory ReportResult.fromJson(Map<String, dynamic> json) => ReportResult(
        columns: (json['columns'] as List<dynamic>).map((e) => ReportColumn.fromJson(e as Map<String, dynamic>)).toList(),
        name: json['name'] as String,
        params: json['params'],
        report: json['report'] as String,
        rows: (json['rows'] as List<dynamic>).map((e) => e).toList(),
        total: (json['total'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'columns': columns.map((e) => e.toJson()).toList(),
        'name': name,
        if (params != null) 'params': params,
        'report': report,
        'rows': rows,
        'total': total,
      };
}

/// One run of a schedule.
class ReportRun {
  final int attempt;
  final String? error;
  final int id;
  final String? ranAt;
  final int rowsCount;
  final int scheduleId;
  /// JSON array of user ids
  final String sentTo;
  /// JSON array of user ids not allowed to see the report, inactive or without an email
  final String skipped;
  final String status;

  const ReportRun({
    required this.attempt,
    this.error,
    required this.id,
    this.ranAt,
    required this.rowsCount,
    required this.scheduleId,
    required this.sentTo,
    required this.skipped,
    required this.status,
  });

  factory ReportRun.fromJson(Map<String, dynamic> json) => ReportRun(
        attempt: (json['attempt'] as num).toInt(),
        error: json['error'] == null ? null : json['error'] as String,
        id: (json['id'] as num).toInt(),
        ranAt: json['ranAt'] == null ? null : json['ranAt'] as String,
        rowsCount: (json['rowsCount'] as num).toInt(),
        scheduleId: (json['scheduleId'] as num).toInt(),
        sentTo: json['sentTo'] as String,
        skipped: json['skipped'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        'attempt': attempt,
        if (error != null) 'error': error,
        'id': id,
        if (ranAt != null) 'ranAt': ranAt,
        'rowsCount': rowsCount,
        'scheduleId': scheduleId,
        'sentTo': sentTo,
        'skipped': skipped,
        'status': status,
      };
}

class ReportSchedule {
  final bool active;
  /// CSV or XLSX
  final String format;
  /// DAILY, WEEKLY or MONTHLY
  final String frequency;
  final int id;
  final String? lastRunAt;
  /// SENT, PARTIAL, FAILED or EMPTY
  final String? lastStatus;
  /// MONTHLY: 1–28
  final int? monthDay;
  final String? nextRunAt;
  final int ownerId;
  /// User ids
  final List<int> recipients;
  final String reportId;
  /// HH:MM in the warehouse's time zone
  final String runTime;
  final String timeZone;
  final int viewId;
  final String viewName;
  final int warehouseId;
  /// WEEKLY: 1 = Monday … 7 = Sunday
  final int? weekday;

  const ReportSchedule({
    required this.active,
    required this.format,
    required this.frequency,
    required this.id,
    this.lastRunAt,
    this.lastStatus,
    this.monthDay,
    this.nextRunAt,
    required this.ownerId,
    required this.recipients,
    required this.reportId,
    required this.runTime,
    required this.timeZone,
    required this.viewId,
    required this.viewName,
    required this.warehouseId,
    this.weekday,
  });

  factory ReportSchedule.fromJson(Map<String, dynamic> json) => ReportSchedule(
        active: json['active'] as bool,
        format: json['format'] as String,
        frequency: json['frequency'] as String,
        id: (json['id'] as num).toInt(),
        lastRunAt: json['lastRunAt'] == null ? null : json['lastRunAt'] as String,
        lastStatus: json['lastStatus'] == null ? null : json['lastStatus'] as String,
        monthDay: json['monthDay'] == null ? null : (json['monthDay'] as num).toInt(),
        nextRunAt: json['nextRunAt'] == null ? null : json['nextRunAt'] as String,
        ownerId: (json['ownerId'] as num).toInt(),
        recipients: (json['recipients'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        reportId: json['reportId'] as String,
        runTime: json['runTime'] as String,
        timeZone: json['timeZone'] as String,
        viewId: (json['viewId'] as num).toInt(),
        viewName: json['viewName'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
        weekday: json['weekday'] == null ? null : (json['weekday'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'active': active,
        'format': format,
        'frequency': frequency,
        'id': id,
        if (lastRunAt != null) 'lastRunAt': lastRunAt,
        if (lastStatus != null) 'lastStatus': lastStatus,
        if (monthDay != null) 'monthDay': monthDay,
        if (nextRunAt != null) 'nextRunAt': nextRunAt,
        'ownerId': ownerId,
        'recipients': recipients,
        'reportId': reportId,
        'runTime': runTime,
        'timeZone': timeZone,
        'viewId': viewId,
        'viewName': viewName,
        'warehouseId': warehouseId,
        if (weekday != null) 'weekday': weekday,
      };
}

class ReportScheduleDto {
  final bool? active;
  /// CSV (default) or XLSX
  final String? format;
  final String frequency;
  final int? monthDay;
  final List<int> recipients;
  /// HH:MM (default 07:00)
  final String? runTime;
  final int viewId;
  /// Whose time zone (0 = the global one)
  final int? warehouseId;
  final int? weekday;

  const ReportScheduleDto({
    this.active,
    this.format,
    required this.frequency,
    this.monthDay,
    required this.recipients,
    this.runTime,
    required this.viewId,
    this.warehouseId,
    this.weekday,
  });

  factory ReportScheduleDto.fromJson(Map<String, dynamic> json) => ReportScheduleDto(
        active: json['active'] == null ? null : json['active'] as bool,
        format: json['format'] == null ? null : json['format'] as String,
        frequency: json['frequency'] as String,
        monthDay: json['monthDay'] == null ? null : (json['monthDay'] as num).toInt(),
        recipients: (json['recipients'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        runTime: json['runTime'] == null ? null : json['runTime'] as String,
        viewId: (json['viewId'] as num).toInt(),
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
        weekday: json['weekday'] == null ? null : (json['weekday'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (format != null) 'format': format,
        'frequency': frequency,
        if (monthDay != null) 'monthDay': monthDay,
        'recipients': recipients,
        if (runTime != null) 'runTime': runTime,
        'viewId': viewId,
        if (warehouseId != null) 'warehouseId': warehouseId,
        if (weekday != null) 'weekday': weekday,
      };
}

class ReportStatusDto {
  final String? note;
  /// OPEN, SENT or ACKNOWLEDGED (the vendor accepted it)
  final String status;

  const ReportStatusDto({
    this.note,
    required this.status,
  });

  factory ReportStatusDto.fromJson(Map<String, dynamic> json) => ReportStatusDto(
        note: json['note'] == null ? null : json['note'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (note != null) 'note': note,
        'status': status,
      };
}

class ReportView {
  /// Column keys in order (empty = every column)
  final List<String> columns;
  final int id;
  /// The caller owns it
  final bool mine;
  final String name;
  final int ownerId;
  final String? ownerName;
  final dynamic params;
  final String reportId;
  final String reportName;
  final bool shared;
  final String? sortColumn;
  final bool sortDesc;
  final String? updatedAt;

  const ReportView({
    required this.columns,
    required this.id,
    required this.mine,
    required this.name,
    required this.ownerId,
    this.ownerName,
    this.params,
    required this.reportId,
    required this.reportName,
    required this.shared,
    this.sortColumn,
    required this.sortDesc,
    this.updatedAt,
  });

  factory ReportView.fromJson(Map<String, dynamic> json) => ReportView(
        columns: (json['columns'] as List<dynamic>).map((e) => e as String).toList(),
        id: (json['id'] as num).toInt(),
        mine: json['mine'] as bool,
        name: json['name'] as String,
        ownerId: (json['ownerId'] as num).toInt(),
        ownerName: json['ownerName'] == null ? null : json['ownerName'] as String,
        params: json['params'],
        reportId: json['reportId'] as String,
        reportName: json['reportName'] as String,
        shared: json['shared'] as bool,
        sortColumn: json['sortColumn'] == null ? null : json['sortColumn'] as String,
        sortDesc: json['sortDesc'] as bool,
        updatedAt: json['updatedAt'] == null ? null : json['updatedAt'] as String,
      );

  Map<String, dynamic> toJson() => {
        'columns': columns,
        'id': id,
        'mine': mine,
        'name': name,
        'ownerId': ownerId,
        if (ownerName != null) 'ownerName': ownerName,
        if (params != null) 'params': params,
        'reportId': reportId,
        'reportName': reportName,
        'shared': shared,
        if (sortColumn != null) 'sortColumn': sortColumn,
        'sortDesc': sortDesc,
        if (updatedAt != null) 'updatedAt': updatedAt,
      };
}

class ReportViewDto {
  final List<String>? columns;
  final String name;
  final dynamic params;
  final String reportId;
  final bool? shared;
  final String? sortColumn;
  final bool? sortDesc;

  const ReportViewDto({
    this.columns,
    required this.name,
    this.params,
    required this.reportId,
    this.shared,
    this.sortColumn,
    this.sortDesc,
  });

  factory ReportViewDto.fromJson(Map<String, dynamic> json) => ReportViewDto(
        columns: json['columns'] == null ? null : (json['columns'] as List<dynamic>).map((e) => e as String).toList(),
        name: json['name'] as String,
        params: json['params'],
        reportId: json['reportId'] as String,
        shared: json['shared'] == null ? null : json['shared'] as bool,
        sortColumn: json['sortColumn'] == null ? null : json['sortColumn'] as String,
        sortDesc: json['sortDesc'] == null ? null : json['sortDesc'] as bool,
      );

  Map<String, dynamic> toJson() => {
        if (columns != null) 'columns': columns,
        'name': name,
        if (params != null) 'params': params,
        'reportId': reportId,
        if (shared != null) 'shared': shared,
        if (sortColumn != null) 'sortColumn': sortColumn,
        if (sortDesc != null) 'sortDesc': sortDesc,
      };
}

class ReportingColumn {
  /// The SQLite declared type (may be empty for computed columns)
  final String dataType;
  final String name;

  const ReportingColumn({
    required this.dataType,
    required this.name,
  });

  factory ReportingColumn.fromJson(Map<String, dynamic> json) => ReportingColumn(
        dataType: json['dataType'] as String,
        name: json['name'] as String,
      );

  Map<String, dynamic> toJson() => {
        'dataType': dataType,
        'name': name,
      };
}

/// What a BI tool can read (`GET /reporting/$metadata`).
class ReportingMetadata {
  /// The live KPIs: GET /api/reporting/kpis
  final List<KpiDefinition> kpis;
  final int pageSize;
  final List<ReportingView> views;

  const ReportingMetadata({
    required this.kpis,
    required this.pageSize,
    required this.views,
  });

  factory ReportingMetadata.fromJson(Map<String, dynamic> json) => ReportingMetadata(
        kpis: (json['kpis'] as List<dynamic>).map((e) => KpiDefinition.fromJson(e as Map<String, dynamic>)).toList(),
        pageSize: (json['pageSize'] as num).toInt(),
        views: (json['views'] as List<dynamic>).map((e) => ReportingView.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'kpis': kpis.map((e) => e.toJson()).toList(),
        'pageSize': pageSize,
        'views': views.map((e) => e.toJson()).toList(),
      };
}

/// One page of a view.
class ReportingPage {
  /// The next page, when this one is full
  final int? nextPage;
  final int page;
  final int pageSize;
  final List<dynamic> rows;
  final String view;

  const ReportingPage({
    this.nextPage,
    required this.page,
    required this.pageSize,
    required this.rows,
    required this.view,
  });

  factory ReportingPage.fromJson(Map<String, dynamic> json) => ReportingPage(
        nextPage: json['nextPage'] == null ? null : (json['nextPage'] as num).toInt(),
        page: (json['page'] as num).toInt(),
        pageSize: (json['pageSize'] as num).toInt(),
        rows: (json['rows'] as List<dynamic>).map((e) => e).toList(),
        view: json['view'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (nextPage != null) 'nextPage': nextPage,
        'page': page,
        'pageSize': pageSize,
        'rows': rows,
        'view': view,
      };
}

class ReportingView {
  final bool byWarehouse;
  final List<ReportingColumn> columns;
  final String description;
  /// Rows come in this column's order
  final String key;
  final String name;
  /// `since` reads this column
  final String sinceColumn;

  const ReportingView({
    required this.byWarehouse,
    required this.columns,
    required this.description,
    required this.key,
    required this.name,
    required this.sinceColumn,
  });

  factory ReportingView.fromJson(Map<String, dynamic> json) => ReportingView(
        byWarehouse: json['byWarehouse'] as bool,
        columns: (json['columns'] as List<dynamic>).map((e) => ReportingColumn.fromJson(e as Map<String, dynamic>)).toList(),
        description: json['description'] as String,
        key: json['key'] as String,
        name: json['name'] as String,
        sinceColumn: json['sinceColumn'] as String,
      );

  Map<String, dynamic> toJson() => {
        'byWarehouse': byWarehouse,
        'columns': columns.map((e) => e.toJson()).toList(),
        'description': description,
        'key': key,
        'name': name,
        'sinceColumn': sinceColumn,
      };
}

/// A change: another time, dock or length, or other details.
class RescheduleDto {
  final String? contactEmail;
  final int? dockId;
  /// Staff only
  final int? minutes;
  final String? note;
  final String? reference;
  final DateTime? startsAt;

  const RescheduleDto({
    this.contactEmail,
    this.dockId,
    this.minutes,
    this.note,
    this.reference,
    this.startsAt,
  });

  factory RescheduleDto.fromJson(Map<String, dynamic> json) => RescheduleDto(
        contactEmail: json['contactEmail'] == null ? null : json['contactEmail'] as String,
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        minutes: json['minutes'] == null ? null : (json['minutes'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        reference: json['reference'] == null ? null : json['reference'] as String,
        startsAt: json['startsAt'] == null ? null : DateTime.parse(json['startsAt'] as String),
      );

  Map<String, dynamic> toJson() => {
        if (contactEmail != null) 'contactEmail': contactEmail,
        if (dockId != null) 'dockId': dockId,
        if (minutes != null) 'minutes': minutes,
        if (note != null) 'note': note,
        if (reference != null) 'reference': reference,
        if (startsAt != null) 'startsAt': startsAt?.toUtc().toIso8601String(),
      };
}

class ResolveAction {
  final int actionId;
  final int refId;
  final String text;

  const ResolveAction({
    required this.actionId,
    required this.refId,
    required this.text,
  });

  factory ResolveAction.fromJson(Map<String, dynamic> json) => ResolveAction(
        actionId: (json['actionId'] as num).toInt(),
        refId: (json['refId'] as num).toInt(),
        text: json['text'] as String,
      );

  Map<String, dynamic> toJson() => {
        'actionId': actionId,
        'refId': refId,
        'text': text,
      };
}

class ResolveActionResponse {
  final int actionId;
  final String? note;
  final int refId;

  const ResolveActionResponse({
    required this.actionId,
    this.note,
    required this.refId,
  });

  factory ResolveActionResponse.fromJson(Map<String, dynamic> json) => ResolveActionResponse(
        actionId: (json['actionId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        refId: (json['refId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'actionId': actionId,
        if (note != null) 'note': note,
        'refId': refId,
      };
}

class ResolveMantainanceIssueDto {
  final String note;
  final int resolver;

  const ResolveMantainanceIssueDto({
    required this.note,
    required this.resolver,
  });

  factory ResolveMantainanceIssueDto.fromJson(Map<String, dynamic> json) => ResolveMantainanceIssueDto(
        note: json['note'] as String,
        resolver: (json['resolver'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'note': note,
        'resolver': resolver,
      };
}

class ReturnArrival {
  final int? customerId;
  final String? customerName;
  /// REFUSED or RMA_CREATED
  final String decision;
  /// Its exception 22, while open
  final int? exceptionId;
  final bool hasPhoto;
  final int id;
  final String? note;
  final String? orderNumber;
  final DateTime recordedAt;
  final String? recordedByName;
  final int? rmaId;
  final String? rmaNumber;
  final String? trackingNumber;
  final int warehouseId;

  const ReturnArrival({
    this.customerId,
    this.customerName,
    required this.decision,
    this.exceptionId,
    required this.hasPhoto,
    required this.id,
    this.note,
    this.orderNumber,
    required this.recordedAt,
    this.recordedByName,
    this.rmaId,
    this.rmaNumber,
    this.trackingNumber,
    required this.warehouseId,
  });

  factory ReturnArrival.fromJson(Map<String, dynamic> json) => ReturnArrival(
        customerId: json['customerId'] == null ? null : (json['customerId'] as num).toInt(),
        customerName: json['customerName'] == null ? null : json['customerName'] as String,
        decision: json['decision'] as String,
        exceptionId: json['exceptionId'] == null ? null : (json['exceptionId'] as num).toInt(),
        hasPhoto: json['hasPhoto'] as bool,
        id: (json['id'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        orderNumber: json['orderNumber'] == null ? null : json['orderNumber'] as String,
        recordedAt: DateTime.parse(json['recordedAt'] as String),
        recordedByName: json['recordedByName'] == null ? null : json['recordedByName'] as String,
        rmaId: json['rmaId'] == null ? null : (json['rmaId'] as num).toInt(),
        rmaNumber: json['rmaNumber'] == null ? null : json['rmaNumber'] as String,
        trackingNumber: json['trackingNumber'] == null ? null : json['trackingNumber'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (customerId != null) 'customerId': customerId,
        if (customerName != null) 'customerName': customerName,
        'decision': decision,
        if (exceptionId != null) 'exceptionId': exceptionId,
        'hasPhoto': hasPhoto,
        'id': id,
        if (note != null) 'note': note,
        if (orderNumber != null) 'orderNumber': orderNumber,
        'recordedAt': recordedAt.toUtc().toIso8601String(),
        if (recordedByName != null) 'recordedByName': recordedByName,
        if (rmaId != null) 'rmaId': rmaId,
        if (rmaNumber != null) 'rmaNumber': rmaNumber,
        if (trackingNumber != null) 'trackingNumber': trackingNumber,
        'warehouseId': warehouseId,
      };
}

/// A decision recorded.
class ReturnDisposition {
  final int? adjustmentId;
  /// PENDING_APPROVAL, POSTED or REJECTED
  final String? adjustmentStatus;
  final List<CheckResult> checklist;
  final DateTime decidedAt;
  final String? decidedByName;
  final String disposition;
  /// The outcome of a refurbish
  final bool followup;
  final String? gradedSku;
  final bool hasPhoto;
  /// The hold the units are on now (none once restocked)
  final String? holdReason;
  final int id;
  final String? lotCode;
  final int lotId;
  final int? moveTaskId;
  final String? note;
  final String? palletScanCode;
  final int qty;
  final int rmaId;
  final String rmaNumber;
  final int rmaReceiptId;
  final String sku;
  final double? value;
  final int? vendorId;
  final String? vendorName;

  const ReturnDisposition({
    this.adjustmentId,
    this.adjustmentStatus,
    required this.checklist,
    required this.decidedAt,
    this.decidedByName,
    required this.disposition,
    required this.followup,
    this.gradedSku,
    required this.hasPhoto,
    this.holdReason,
    required this.id,
    this.lotCode,
    required this.lotId,
    this.moveTaskId,
    this.note,
    this.palletScanCode,
    required this.qty,
    required this.rmaId,
    required this.rmaNumber,
    required this.rmaReceiptId,
    required this.sku,
    this.value,
    this.vendorId,
    this.vendorName,
  });

  factory ReturnDisposition.fromJson(Map<String, dynamic> json) => ReturnDisposition(
        adjustmentId: json['adjustmentId'] == null ? null : (json['adjustmentId'] as num).toInt(),
        adjustmentStatus: json['adjustmentStatus'] == null ? null : json['adjustmentStatus'] as String,
        checklist: (json['checklist'] as List<dynamic>).map((e) => CheckResult.fromJson(e as Map<String, dynamic>)).toList(),
        decidedAt: DateTime.parse(json['decidedAt'] as String),
        decidedByName: json['decidedByName'] == null ? null : json['decidedByName'] as String,
        disposition: json['disposition'] as String,
        followup: json['followup'] as bool,
        gradedSku: json['gradedSku'] == null ? null : json['gradedSku'] as String,
        hasPhoto: json['hasPhoto'] as bool,
        holdReason: json['holdReason'] == null ? null : json['holdReason'] as String,
        id: (json['id'] as num).toInt(),
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        moveTaskId: json['moveTaskId'] == null ? null : (json['moveTaskId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
        rmaId: (json['rmaId'] as num).toInt(),
        rmaNumber: json['rmaNumber'] as String,
        rmaReceiptId: (json['rmaReceiptId'] as num).toInt(),
        sku: json['sku'] as String,
        value: json['value'] == null ? null : (json['value'] as num).toDouble(),
        vendorId: json['vendorId'] == null ? null : (json['vendorId'] as num).toInt(),
        vendorName: json['vendorName'] == null ? null : json['vendorName'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (adjustmentId != null) 'adjustmentId': adjustmentId,
        if (adjustmentStatus != null) 'adjustmentStatus': adjustmentStatus,
        'checklist': checklist.map((e) => e.toJson()).toList(),
        'decidedAt': decidedAt.toUtc().toIso8601String(),
        if (decidedByName != null) 'decidedByName': decidedByName,
        'disposition': disposition,
        'followup': followup,
        if (gradedSku != null) 'gradedSku': gradedSku,
        'hasPhoto': hasPhoto,
        if (holdReason != null) 'holdReason': holdReason,
        'id': id,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        if (moveTaskId != null) 'moveTaskId': moveTaskId,
        if (note != null) 'note': note,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'qty': qty,
        'rmaId': rmaId,
        'rmaNumber': rmaNumber,
        'rmaReceiptId': rmaReceiptId,
        'sku': sku,
        if (value != null) 'value': value,
        if (vendorId != null) 'vendorId': vendorId,
        if (vendorName != null) 'vendorName': vendorName,
      };
}

/// Returns work in hand (KI-128)
class ReturnKpis {
  /// Returned lots waiting for a disposition decision
  final int awaitingDisposition;
  /// RMAs open or partly received
  final int openRmas;
  /// Recalls in force (active or recovering), the warehouse's and every warehouse's
  final int recalls;

  const ReturnKpis({
    required this.awaitingDisposition,
    required this.openRmas,
    required this.recalls,
  });

  factory ReturnKpis.fromJson(Map<String, dynamic> json) => ReturnKpis(
        awaitingDisposition: (json['awaitingDisposition'] as num).toInt(),
        openRmas: (json['openRmas'] as num).toInt(),
        recalls: (json['recalls'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'awaitingDisposition': awaitingDisposition,
        'openRmas': openRmas,
        'recalls': recalls,
      };
}

/// A returned lot waiting for its disposition.
class ReturnPending {
  /// Can it be restocked? (not a recall's return, nor under a recall hold)
  final bool canRestock;
  final List<String> checklist;
  /// SEALED, OPENED or DAMAGED
  final String condition;
  final String? customerName;
  /// Graded items it may be restocked as
  final List<String> gradedSkus;
  final int holdId;
  final String? itemName;
  final int lineNumber;
  final String? lotCode;
  final int lotId;
  /// The lot it shipped from isn't known
  final bool originUnknown;
  /// Waiting longer than `return_disposition_overdue_hours`
  final bool overdue;
  final int? palletId;
  final String? palletScanCode;
  final int qty;
  final int receiptId;
  final DateTime receivedAt;
  final String returnReason;
  final int rmaId;
  final String rmaNumber;
  /// CUSTOMER or RECALL: a recall's returns are never restocked
  final String rmaType;
  /// The return-context QC rule that applies, if any: its checklist must be answered
  final String? ruleName;
  /// The serials in the lot
  final List<String> serials;
  final String sku;
  final String? storageName;
  /// The item's preferred vendor, the default for RETURN_TO_VENDOR
  final int? vendorId;
  final String? vendorName;
  final int warehouseId;

  const ReturnPending({
    required this.canRestock,
    required this.checklist,
    required this.condition,
    this.customerName,
    required this.gradedSkus,
    required this.holdId,
    this.itemName,
    required this.lineNumber,
    this.lotCode,
    required this.lotId,
    required this.originUnknown,
    required this.overdue,
    this.palletId,
    this.palletScanCode,
    required this.qty,
    required this.receiptId,
    required this.receivedAt,
    required this.returnReason,
    required this.rmaId,
    required this.rmaNumber,
    required this.rmaType,
    this.ruleName,
    required this.serials,
    required this.sku,
    this.storageName,
    this.vendorId,
    this.vendorName,
    required this.warehouseId,
  });

  factory ReturnPending.fromJson(Map<String, dynamic> json) => ReturnPending(
        canRestock: json['canRestock'] as bool,
        checklist: (json['checklist'] as List<dynamic>).map((e) => e as String).toList(),
        condition: json['condition'] as String,
        customerName: json['customerName'] == null ? null : json['customerName'] as String,
        gradedSkus: (json['gradedSkus'] as List<dynamic>).map((e) => e as String).toList(),
        holdId: (json['holdId'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lineNumber: (json['lineNumber'] as num).toInt(),
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        originUnknown: json['originUnknown'] as bool,
        overdue: json['overdue'] as bool,
        palletId: json['palletId'] == null ? null : (json['palletId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
        receiptId: (json['receiptId'] as num).toInt(),
        receivedAt: DateTime.parse(json['receivedAt'] as String),
        returnReason: json['returnReason'] as String,
        rmaId: (json['rmaId'] as num).toInt(),
        rmaNumber: json['rmaNumber'] as String,
        rmaType: json['rmaType'] as String,
        ruleName: json['ruleName'] == null ? null : json['ruleName'] as String,
        serials: (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        sku: json['sku'] as String,
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
        vendorId: json['vendorId'] == null ? null : (json['vendorId'] as num).toInt(),
        vendorName: json['vendorName'] == null ? null : json['vendorName'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'canRestock': canRestock,
        'checklist': checklist,
        'condition': condition,
        if (customerName != null) 'customerName': customerName,
        'gradedSkus': gradedSkus,
        'holdId': holdId,
        if (itemName != null) 'itemName': itemName,
        'lineNumber': lineNumber,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        'originUnknown': originUnknown,
        'overdue': overdue,
        if (palletId != null) 'palletId': palletId,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'qty': qty,
        'receiptId': receiptId,
        'receivedAt': receivedAt.toUtc().toIso8601String(),
        'returnReason': returnReason,
        'rmaId': rmaId,
        'rmaNumber': rmaNumber,
        'rmaType': rmaType,
        if (ruleName != null) 'ruleName': ruleName,
        'serials': serials,
        'sku': sku,
        if (storageName != null) 'storageName': storageName,
        if (vendorId != null) 'vendorId': vendorId,
        if (vendorName != null) 'vendorName': vendorName,
        'warehouseId': warehouseId,
      };
}

class ReturnReason {
  final bool? active;
  final String code;
  final String description;
  /// On an RMA line: it can't be retired
  final bool? inUse;

  const ReturnReason({
    this.active,
    required this.code,
    required this.description,
    this.inUse,
  });

  factory ReturnReason.fromJson(Map<String, dynamic> json) => ReturnReason(
        active: json['active'] == null ? null : json['active'] as bool,
        code: json['code'] as String,
        description: json['description'] as String,
        inUse: json['inUse'] == null ? null : json['inUse'] as bool,
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        'code': code,
        'description': description,
        if (inUse != null) 'inUse': inUse,
      };
}

/// What an order shipped and can still be returned, by line, with the lots that shipped.
class ReturnableLine {
  final String? itemName;
  final int lineNumber;
  final List<ReturnableLot> lots;
  final int orderLineId;
  /// On other RMAs
  final int qtyAuthorized;
  final int qtyReturnable;
  final int qtyShipped;
  final String sku;

  const ReturnableLine({
    this.itemName,
    required this.lineNumber,
    required this.lots,
    required this.orderLineId,
    required this.qtyAuthorized,
    required this.qtyReturnable,
    required this.qtyShipped,
    required this.sku,
  });

  factory ReturnableLine.fromJson(Map<String, dynamic> json) => ReturnableLine(
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lineNumber: (json['lineNumber'] as num).toInt(),
        lots: (json['lots'] as List<dynamic>).map((e) => ReturnableLot.fromJson(e as Map<String, dynamic>)).toList(),
        orderLineId: (json['orderLineId'] as num).toInt(),
        qtyAuthorized: (json['qtyAuthorized'] as num).toInt(),
        qtyReturnable: (json['qtyReturnable'] as num).toInt(),
        qtyShipped: (json['qtyShipped'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (itemName != null) 'itemName': itemName,
        'lineNumber': lineNumber,
        'lots': lots.map((e) => e.toJson()).toList(),
        'orderLineId': orderLineId,
        'qtyAuthorized': qtyAuthorized,
        'qtyReturnable': qtyReturnable,
        'qtyShipped': qtyShipped,
        'sku': sku,
      };
}

class ReturnableLot {
  final DateTime? bestBy;
  final int loadId;
  final String? lotCode;
  /// The lot that left on the load
  final int lotId;
  final int qty;

  const ReturnableLot({
    this.bestBy,
    required this.loadId,
    this.lotCode,
    required this.lotId,
    required this.qty,
  });

  factory ReturnableLot.fromJson(Map<String, dynamic> json) => ReturnableLot(
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        loadId: (json['loadId'] as num).toInt(),
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        'loadId': loadId,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        'qty': qty,
      };
}

/// A row of the returns report (`GET /reports/returns`).
class ReturnsReportRow {
  /// The reason code, disposition, customer, or SKU
  final String key;
  final String? label;
  final double? returnRate;
  /// For `groupBy=sku`: units shipped in the same period, and returned ÷ shipped
  final int? shipped;
  final int units;
  /// At the cost the units came back at
  final double value;

  const ReturnsReportRow({
    required this.key,
    this.label,
    this.returnRate,
    this.shipped,
    required this.units,
    required this.value,
  });

  factory ReturnsReportRow.fromJson(Map<String, dynamic> json) => ReturnsReportRow(
        key: json['key'] as String,
        label: json['label'] == null ? null : json['label'] as String,
        returnRate: json['returnRate'] == null ? null : (json['returnRate'] as num).toDouble(),
        shipped: json['shipped'] == null ? null : (json['shipped'] as num).toInt(),
        units: (json['units'] as num).toInt(),
        value: (json['value'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'key': key,
        if (label != null) 'label': label,
        if (returnRate != null) 'returnRate': returnRate,
        if (shipped != null) 'shipped': shipped,
        'units': units,
        'value': value,
      };
}

/// A return authorization.
class Rma {
  final DateTime? closedAt;
  final DateTime? createdAt;
  final String? createdByName;
  final int? customerId;
  final String? customerName;
  final String? customerPo;
  final String? customerReference;
  final DateTime? expiresAt;
  final int id;
  final List<RmaLine> lines;
  /// The receiving load a bulk return arrives on
  final int? loadId;
  final String? note;
  final int? orderId;
  final String? orderNumber;
  /// Base units, all lines
  final int qtyAuthorized;
  /// Given a disposition (§18.2)
  final int qtyDecided;
  /// Units received whose original lot isn't known: a recall by lot code won't cover them
  final int qtyOriginUnknown;
  final int qtyReceived;
  final int? recallId;
  final List<RmaReceipt> receipts;
  /// RMA-00012: the label's barcode
  final String rmaNumber;
  /// CUSTOMER or RECALL
  final String rmaType;
  /// OPEN, PARTIALLY_RECEIVED, RECEIVED, CLOSED, CANCELLED or EXPIRED
  final String status;
  /// Made at the dock for a return that came without one (exception 22)
  final bool unauthorized;
  final int warehouseId;

  const Rma({
    this.closedAt,
    this.createdAt,
    this.createdByName,
    this.customerId,
    this.customerName,
    this.customerPo,
    this.customerReference,
    this.expiresAt,
    required this.id,
    required this.lines,
    this.loadId,
    this.note,
    this.orderId,
    this.orderNumber,
    required this.qtyAuthorized,
    required this.qtyDecided,
    required this.qtyOriginUnknown,
    required this.qtyReceived,
    this.recallId,
    required this.receipts,
    required this.rmaNumber,
    required this.rmaType,
    required this.status,
    required this.unauthorized,
    required this.warehouseId,
  });

  factory Rma.fromJson(Map<String, dynamic> json) => Rma(
        closedAt: json['closedAt'] == null ? null : DateTime.parse(json['closedAt'] as String),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdByName: json['createdByName'] == null ? null : json['createdByName'] as String,
        customerId: json['customerId'] == null ? null : (json['customerId'] as num).toInt(),
        customerName: json['customerName'] == null ? null : json['customerName'] as String,
        customerPo: json['customerPo'] == null ? null : json['customerPo'] as String,
        customerReference: json['customerReference'] == null ? null : json['customerReference'] as String,
        expiresAt: json['expiresAt'] == null ? null : DateTime.parse(json['expiresAt'] as String),
        id: (json['id'] as num).toInt(),
        lines: (json['lines'] as List<dynamic>).map((e) => RmaLine.fromJson(e as Map<String, dynamic>)).toList(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        orderId: json['orderId'] == null ? null : (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] == null ? null : json['orderNumber'] as String,
        qtyAuthorized: (json['qtyAuthorized'] as num).toInt(),
        qtyDecided: (json['qtyDecided'] as num).toInt(),
        qtyOriginUnknown: (json['qtyOriginUnknown'] as num).toInt(),
        qtyReceived: (json['qtyReceived'] as num).toInt(),
        recallId: json['recallId'] == null ? null : (json['recallId'] as num).toInt(),
        receipts: (json['receipts'] as List<dynamic>).map((e) => RmaReceipt.fromJson(e as Map<String, dynamic>)).toList(),
        rmaNumber: json['rmaNumber'] as String,
        rmaType: json['rmaType'] as String,
        status: json['status'] as String,
        unauthorized: json['unauthorized'] as bool,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (closedAt != null) 'closedAt': closedAt?.toUtc().toIso8601String(),
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdByName != null) 'createdByName': createdByName,
        if (customerId != null) 'customerId': customerId,
        if (customerName != null) 'customerName': customerName,
        if (customerPo != null) 'customerPo': customerPo,
        if (customerReference != null) 'customerReference': customerReference,
        if (expiresAt != null) 'expiresAt': expiresAt?.toUtc().toIso8601String(),
        'id': id,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (loadId != null) 'loadId': loadId,
        if (note != null) 'note': note,
        if (orderId != null) 'orderId': orderId,
        if (orderNumber != null) 'orderNumber': orderNumber,
        'qtyAuthorized': qtyAuthorized,
        'qtyDecided': qtyDecided,
        'qtyOriginUnknown': qtyOriginUnknown,
        'qtyReceived': qtyReceived,
        if (recallId != null) 'recallId': recallId,
        'receipts': receipts.map((e) => e.toJson()).toList(),
        'rmaNumber': rmaNumber,
        'rmaType': rmaType,
        'status': status,
        'unauthorized': unauthorized,
        'warehouseId': warehouseId,
      };
}

/// A new RMA (`POST /rmas`).
class RmaDto {
  /// A company that is a customer; the order's when left out
  final int? customerId;
  final String? customerReference;
  final List<RmaLineDto> lines;
  final String? note;
  /// The order returned from; without one, any SKU of the warehouse may be authorized
  final int? orderId;
  final int warehouseId;

  const RmaDto({
    this.customerId,
    this.customerReference,
    required this.lines,
    this.note,
    this.orderId,
    required this.warehouseId,
  });

  factory RmaDto.fromJson(Map<String, dynamic> json) => RmaDto(
        customerId: json['customerId'] == null ? null : (json['customerId'] as num).toInt(),
        customerReference: json['customerReference'] == null ? null : json['customerReference'] as String,
        lines: (json['lines'] as List<dynamic>).map((e) => RmaLineDto.fromJson(e as Map<String, dynamic>)).toList(),
        note: json['note'] == null ? null : json['note'] as String,
        orderId: json['orderId'] == null ? null : (json['orderId'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (customerId != null) 'customerId': customerId,
        if (customerReference != null) 'customerReference': customerReference,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (note != null) 'note': note,
        if (orderId != null) 'orderId': orderId,
        'warehouseId': warehouseId,
      };
}

class RmaLine {
  final String? expectedLotCode;
  final int id;
  final String? itemName;
  final int lineNumber;
  final int? orderLineId;
  /// Base units
  final int qtyAuthorized;
  final int qtyDecided;
  final int qtyReceived;
  final String returnReason;
  /// The serial tracking of the item: NONE, OUTBOUND or FULL
  final String serialTracking;
  final List<String> serials;
  final String sku;

  const RmaLine({
    this.expectedLotCode,
    required this.id,
    this.itemName,
    required this.lineNumber,
    this.orderLineId,
    required this.qtyAuthorized,
    required this.qtyDecided,
    required this.qtyReceived,
    required this.returnReason,
    required this.serialTracking,
    required this.serials,
    required this.sku,
  });

  factory RmaLine.fromJson(Map<String, dynamic> json) => RmaLine(
        expectedLotCode: json['expectedLotCode'] == null ? null : json['expectedLotCode'] as String,
        id: (json['id'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lineNumber: (json['lineNumber'] as num).toInt(),
        orderLineId: json['orderLineId'] == null ? null : (json['orderLineId'] as num).toInt(),
        qtyAuthorized: (json['qtyAuthorized'] as num).toInt(),
        qtyDecided: (json['qtyDecided'] as num).toInt(),
        qtyReceived: (json['qtyReceived'] as num).toInt(),
        returnReason: json['returnReason'] as String,
        serialTracking: json['serialTracking'] as String,
        serials: (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (expectedLotCode != null) 'expectedLotCode': expectedLotCode,
        'id': id,
        if (itemName != null) 'itemName': itemName,
        'lineNumber': lineNumber,
        if (orderLineId != null) 'orderLineId': orderLineId,
        'qtyAuthorized': qtyAuthorized,
        'qtyDecided': qtyDecided,
        'qtyReceived': qtyReceived,
        'returnReason': returnReason,
        'serialTracking': serialTracking,
        'serials': serials,
        'sku': sku,
      };
}

/// A line of a new RMA: an order line (its SKU), or a SKU of the warehouse.
class RmaLineDto {
  final String? expectedLotCode;
  /// For a SKU scanned as a GTIN
  final String? gtin;
  /// The order line returned; its SKU is the line's
  final int? orderLineId;
  final int qty;
  /// A return reason code, e.g. DEFECTIVE
  final String returnReason;
  /// For serial-tracked items: the serials expected back
  final List<String>? serials;
  final String? sku;
  /// The unit `qty` is in (the base unit when left out)
  final String? uom;

  const RmaLineDto({
    this.expectedLotCode,
    this.gtin,
    this.orderLineId,
    required this.qty,
    required this.returnReason,
    this.serials,
    this.sku,
    this.uom,
  });

  factory RmaLineDto.fromJson(Map<String, dynamic> json) => RmaLineDto(
        expectedLotCode: json['expectedLotCode'] == null ? null : json['expectedLotCode'] as String,
        gtin: json['gtin'] == null ? null : json['gtin'] as String,
        orderLineId: json['orderLineId'] == null ? null : (json['orderLineId'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        returnReason: json['returnReason'] as String,
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        sku: json['sku'] == null ? null : json['sku'] as String,
        uom: json['uom'] == null ? null : json['uom'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (expectedLotCode != null) 'expectedLotCode': expectedLotCode,
        if (gtin != null) 'gtin': gtin,
        if (orderLineId != null) 'orderLineId': orderLineId,
        'qty': qty,
        'returnReason': returnReason,
        if (serials != null) 'serials': serials,
        if (sku != null) 'sku': sku,
        if (uom != null) 'uom': uom,
      };
}

/// Attaching an RMA to a receiving load (`PUT /rmas/{id}/load`).
class RmaLoadDto {
  final int loadId;

  const RmaLoadDto({
    required this.loadId,
  });

  factory RmaLoadDto.fromJson(Map<String, dynamic> json) => RmaLoadDto(
        loadId: (json['loadId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'loadId': loadId,
      };
}

class RmaReceipt {
  /// SEALED, OPENED or DAMAGED
  final String condition;
  final bool hasPhoto;
  final int id;
  final int lineNumber;
  final String? lotCode;
  /// The new lot the units became
  final int lotId;
  /// The lot they shipped from, when known
  final int? originalLotId;
  /// More than the line authorized (allowed by `returns_allow_over_receipt`)
  final bool overReceipt;
  final String? palletScanCode;
  final int qty;
  /// Units given a disposition
  final int qtyDecided;
  /// Units still waiting for one (on the RETURN_PENDING hold)
  final int qtyPending;
  final DateTime receivedAt;
  final String? receivedByName;
  final int rmaLineId;
  final String sku;
  final String? storageName;

  const RmaReceipt({
    required this.condition,
    required this.hasPhoto,
    required this.id,
    required this.lineNumber,
    this.lotCode,
    required this.lotId,
    this.originalLotId,
    required this.overReceipt,
    this.palletScanCode,
    required this.qty,
    required this.qtyDecided,
    required this.qtyPending,
    required this.receivedAt,
    this.receivedByName,
    required this.rmaLineId,
    required this.sku,
    this.storageName,
  });

  factory RmaReceipt.fromJson(Map<String, dynamic> json) => RmaReceipt(
        condition: json['condition'] as String,
        hasPhoto: json['hasPhoto'] as bool,
        id: (json['id'] as num).toInt(),
        lineNumber: (json['lineNumber'] as num).toInt(),
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        originalLotId: json['originalLotId'] == null ? null : (json['originalLotId'] as num).toInt(),
        overReceipt: json['overReceipt'] as bool,
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
        qtyDecided: (json['qtyDecided'] as num).toInt(),
        qtyPending: (json['qtyPending'] as num).toInt(),
        receivedAt: DateTime.parse(json['receivedAt'] as String),
        receivedByName: json['receivedByName'] == null ? null : json['receivedByName'] as String,
        rmaLineId: (json['rmaLineId'] as num).toInt(),
        sku: json['sku'] as String,
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'condition': condition,
        'hasPhoto': hasPhoto,
        'id': id,
        'lineNumber': lineNumber,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        if (originalLotId != null) 'originalLotId': originalLotId,
        'overReceipt': overReceipt,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'qty': qty,
        'qtyDecided': qtyDecided,
        'qtyPending': qtyPending,
        'receivedAt': receivedAt.toUtc().toIso8601String(),
        if (receivedByName != null) 'receivedByName': receivedByName,
        'rmaLineId': rmaLineId,
        'sku': sku,
        if (storageName != null) 'storageName': storageName,
      };
}

/// A status change (`PUT /rmas/{id}/status`): CANCELLED (nothing received) or CLOSED.
class RmaStatusDto {
  final String? note;
  final String status;

  const RmaStatusDto({
    this.note,
    required this.status,
  });

  factory RmaStatusDto.fromJson(Map<String, dynamic> json) => RmaStatusDto(
        note: json['note'] == null ? null : json['note'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (note != null) 'note': note,
        'status': status,
      };
}

class RoleChangeDto {
  final String role;

  const RoleChangeDto({
    required this.role,
  });

  factory RoleChangeDto.fromJson(Map<String, dynamic> json) => RoleChangeDto(
        role: json['role'] as String,
      );

  Map<String, dynamic> toJson() => {
        'role': role,
      };
}

/// A role and what it may do.
class RoleInfo {
  final String description;
  final List<String> permissions;
  final String role;

  const RoleInfo({
    required this.description,
    required this.permissions,
    required this.role,
  });

  factory RoleInfo.fromJson(Map<String, dynamic> json) => RoleInfo(
        description: json['description'] as String,
        permissions: (json['permissions'] as List<dynamic>).map((e) => e as String).toList(),
        role: json['role'] as String,
      );

  Map<String, dynamic> toJson() => {
        'description': description,
        'permissions': permissions,
        'role': role,
      };
}

/// The stops in the order to visit them, and the walk.
class Route {
  /// The walk's length in millimetres, between the stops on the plan
  final int length;
  /// The points walked through, in floor millimetres, from the first stop to the last
  final List<List<int>> path;
  /// In walking order; stops not on the plan come last, in walk order
  final List<RouteStop> stops;
  /// Whether the walk follows aisles (false: straight lines, as the published layout has none)
  final bool usesAisles;
  /// The same stops visited in the current walk order (region, pick sequence, name), for comparison
  final int walkOrderLength;

  const Route({
    required this.length,
    required this.path,
    required this.stops,
    required this.usesAisles,
    required this.walkOrderLength,
  });

  factory Route.fromJson(Map<String, dynamic> json) => Route(
        length: (json['length'] as num).toInt(),
        path: (json['path'] as List<dynamic>).map((e) => (e as List<dynamic>).map((e) => (e as num).toInt()).toList()).toList(),
        stops: (json['stops'] as List<dynamic>).map((e) => RouteStop.fromJson(e as Map<String, dynamic>)).toList(),
        usesAisles: json['usesAisles'] as bool,
        walkOrderLength: (json['walkOrderLength'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'length': length,
        'path': path,
        'stops': stops.map((e) => e.toJson()).toList(),
        'usesAisles': usesAisles,
        'walkOrderLength': walkOrderLength,
      };
}

/// What to route: one of a wave (its open pick tasks), some tasks, or some locations.
class RouteDto {
  final List<int>? storageIds;
  final List<int>? taskIds;
  final int? waveId;

  const RouteDto({
    this.storageIds,
    this.taskIds,
    this.waveId,
  });

  factory RouteDto.fromJson(Map<String, dynamic> json) => RouteDto(
        storageIds: json['storageIds'] == null ? null : (json['storageIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        taskIds: json['taskIds'] == null ? null : (json['taskIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        waveId: json['waveId'] == null ? null : (json['waveId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (storageIds != null) 'storageIds': storageIds,
        if (taskIds != null) 'taskIds': taskIds,
        if (waveId != null) 'waveId': waveId,
      };
}

/// A location to visit, with the tasks there.
class RouteStop {
  final String name;
  final int storageId;
  final List<int> taskIds;
  /// Where it is reached from, in floor millimetres (none when it isn't on the plan)
  final int? x;
  final int? y;

  const RouteStop({
    required this.name,
    required this.storageId,
    required this.taskIds,
    this.x,
    this.y,
  });

  factory RouteStop.fromJson(Map<String, dynamic> json) => RouteStop(
        name: json['name'] as String,
        storageId: (json['storageId'] as num).toInt(),
        taskIds: (json['taskIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        x: json['x'] == null ? null : (json['x'] as num).toInt(),
        y: json['y'] == null ? null : (json['y'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'name': name,
        'storageId': storageId,
        'taskIds': taskIds,
        if (x != null) 'x': x,
        if (y != null) 'y': y,
      };
}

/// Stock that could go back to a vendor.
class RtvCandidate {
  /// On an RTV_PENDING hold since
  final DateTime heldSince;
  /// What it is held for: RTV_PENDING, QC_FAILED, DAMAGE or RECALL
  final String holdReason;
  final String? itemName;
  final String? lotCode;
  final int lotId;
  final String? palletScanCode;
  final int qty;
  /// The line reason it would take
  final String reason;
  final String sku;
  final String? sourceRef;
  final String? storageName;
  final double? unitCost;
  final double? value;
  /// Who it would go back to: the disposition's vendor, else the item's preferred vendor
  final int? vendorId;
  final String? vendorName;

  const RtvCandidate({
    required this.heldSince,
    required this.holdReason,
    this.itemName,
    this.lotCode,
    required this.lotId,
    this.palletScanCode,
    required this.qty,
    required this.reason,
    required this.sku,
    this.sourceRef,
    this.storageName,
    this.unitCost,
    this.value,
    this.vendorId,
    this.vendorName,
  });

  factory RtvCandidate.fromJson(Map<String, dynamic> json) => RtvCandidate(
        heldSince: DateTime.parse(json['heldSince'] as String),
        holdReason: json['holdReason'] as String,
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
        reason: json['reason'] as String,
        sku: json['sku'] as String,
        sourceRef: json['sourceRef'] == null ? null : json['sourceRef'] as String,
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
        unitCost: json['unitCost'] == null ? null : (json['unitCost'] as num).toDouble(),
        value: json['value'] == null ? null : (json['value'] as num).toDouble(),
        vendorId: json['vendorId'] == null ? null : (json['vendorId'] as num).toInt(),
        vendorName: json['vendorName'] == null ? null : json['vendorName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'heldSince': heldSince.toUtc().toIso8601String(),
        'holdReason': holdReason,
        if (itemName != null) 'itemName': itemName,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'qty': qty,
        'reason': reason,
        'sku': sku,
        if (sourceRef != null) 'sourceRef': sourceRef,
        if (storageName != null) 'storageName': storageName,
        if (unitCost != null) 'unitCost': unitCost,
        if (value != null) 'value': value,
        if (vendorId != null) 'vendorId': vendorId,
        if (vendorName != null) 'vendorName': vendorName,
      };
}

/// What a rules run did.
class RulesRunResult {
  final int durationMs;
  /// Open exceptions after the run
  final int openExceptions;
  /// Settings reloaded before the run
  final int settings;

  const RulesRunResult({
    required this.durationMs,
    required this.openExceptions,
    required this.settings,
  });

  factory RulesRunResult.fromJson(Map<String, dynamic> json) => RulesRunResult(
        durationMs: (json['durationMs'] as num).toInt(),
        openExceptions: (json['openExceptions'] as num).toInt(),
        settings: (json['settings'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'durationMs': durationMs,
        'openExceptions': openExceptions,
        'settings': settings,
      };
}

class RunDto {
  final int warehouseId;

  const RunDto({
    required this.warehouseId,
  });

  factory RunDto.fromJson(Map<String, dynamic> json) => RunDto(
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'warehouseId': warehouseId,
      };
}

/// A pallet found by its scan code, with its lots and load.
class ScannedPallet {
  final CrossDockPlan? crossDock;
  /// When stock on it is held, what the floor should know, e.g. "QC hold: take it to quarantine" (design.md §16.4)
  final String? holdNote;
  /// Always set in a response (design.md §24.4)
  final int id;
  final int? loadId;
  final String? loadStatus;
  final String? loadType;
  final List<LotDto> lots;
  /// RECEIVE, PUTAWAY, CROSS_DOCK or NONE: what the floor should do with the pallet next
  final String nextStep;
  final String scanCode;
  final StorageLocation? storage;
  final int? warehouseId;

  const ScannedPallet({
    this.crossDock,
    this.holdNote,
    required this.id,
    this.loadId,
    this.loadStatus,
    this.loadType,
    required this.lots,
    required this.nextStep,
    required this.scanCode,
    this.storage,
    this.warehouseId,
  });

  factory ScannedPallet.fromJson(Map<String, dynamic> json) => ScannedPallet(
        crossDock: json['crossDock'] == null ? null : CrossDockPlan.fromJson(json['crossDock'] as Map<String, dynamic>),
        holdNote: json['holdNote'] == null ? null : json['holdNote'] as String,
        id: (json['id'] as num).toInt(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        loadStatus: json['loadStatus'] == null ? null : json['loadStatus'] as String,
        loadType: json['loadType'] == null ? null : json['loadType'] as String,
        lots: (json['lots'] as List<dynamic>).map((e) => LotDto.fromJson(e as Map<String, dynamic>)).toList(),
        nextStep: json['nextStep'] as String,
        scanCode: json['scanCode'] as String,
        storage: json['storage'] == null ? null : StorageLocation.fromJson(json['storage'] as Map<String, dynamic>),
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (crossDock != null) 'crossDock': crossDock?.toJson(),
        if (holdNote != null) 'holdNote': holdNote,
        'id': id,
        if (loadId != null) 'loadId': loadId,
        if (loadStatus != null) 'loadStatus': loadStatus,
        if (loadType != null) 'loadType': loadType,
        'lots': lots.map((e) => e.toJson()).toList(),
        'nextStep': nextStep,
        'scanCode': scanCode,
        if (storage != null) 'storage': storage?.toJson(),
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// The schedule for each worker
class Schedule {
  /// METADATA: Active flag
  final bool? active;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  /// Optional end date - otherwise use the shift-ids end date and default shift end time
  final DateTime? endDate;
  final int? id;
  /// YYYY-MM-DD-ShiftNumber
  final String shiftId;
  /// Optional start date - otherwise use the shift-ids start date and default shift start time
  final DateTime? startDate;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  /// The warehouse id
  final int warehouseId;
  /// The worker id
  final int workerId;

  const Schedule({
    this.active,
    this.createdAt,
    this.createdBy,
    this.endDate,
    this.id,
    required this.shiftId,
    this.startDate,
    this.updatedAt,
    this.updatedBy,
    required this.warehouseId,
    required this.workerId,
  });

  factory Schedule.fromJson(Map<String, dynamic> json) => Schedule(
        active: json['active'] == null ? null : json['active'] as bool,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        endDate: json['endDate'] == null ? null : DateTime.parse(json['endDate'] as String),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        shiftId: json['shiftId'] as String,
        startDate: json['startDate'] == null ? null : DateTime.parse(json['startDate'] as String),
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
        workerId: (json['workerId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        if (endDate != null) 'endDate': endDate?.toUtc().toIso8601String(),
        if (id != null) 'id': id,
        'shiftId': shiftId,
        if (startDate != null) 'startDate': startDate?.toUtc().toIso8601String(),
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'warehouseId': warehouseId,
        'workerId': workerId,
      };
}

/// Counts to schedule.
class ScheduleCountsDto {
  /// YYYY-MM-DD; today when left out
  final String? scheduledFor;
  final List<int> storageIds;
  final int warehouseId;

  const ScheduleCountsDto({
    this.scheduledFor,
    required this.storageIds,
    required this.warehouseId,
  });

  factory ScheduleCountsDto.fromJson(Map<String, dynamic> json) => ScheduleCountsDto(
        scheduledFor: json['scheduledFor'] == null ? null : json['scheduledFor'] as String,
        storageIds: (json['storageIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (scheduledFor != null) 'scheduledFor': scheduledFor,
        'storageIds': storageIds,
        'warehouseId': warehouseId,
      };
}

class ScheduleDto {
  /// METADATA: Active flag
  final bool? active;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  /// Optional end date - otherwise use the shift-ids end date and default shift end time
  final DateTime? endDate;
  final int? id;
  /// YYYY-MM-DD-ShiftNumber
  final String shiftId;
  /// Optional start date - otherwise use the shift-ids start date and default shift start time
  final DateTime? startDate;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  /// The warehouse id
  final int warehouseId;
  /// The worker id
  final int workerId;

  const ScheduleDto({
    this.active,
    this.createdAt,
    this.createdBy,
    this.endDate,
    this.id,
    required this.shiftId,
    this.startDate,
    this.updatedAt,
    this.updatedBy,
    required this.warehouseId,
    required this.workerId,
  });

  factory ScheduleDto.fromJson(Map<String, dynamic> json) => ScheduleDto(
        active: json['active'] == null ? null : json['active'] as bool,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        endDate: json['endDate'] == null ? null : DateTime.parse(json['endDate'] as String),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        shiftId: json['shiftId'] as String,
        startDate: json['startDate'] == null ? null : DateTime.parse(json['startDate'] as String),
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
        workerId: (json['workerId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        if (endDate != null) 'endDate': endDate?.toUtc().toIso8601String(),
        if (id != null) 'id': id,
        'shiftId': shiftId,
        if (startDate != null) 'startDate': startDate?.toUtc().toIso8601String(),
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'warehouseId': warehouseId,
        'workerId': workerId,
      };
}

/// What was scheduled.
class ScheduledCounts {
  final List<int> created;
  /// Locations skipped because they already have a pending count
  final List<int> skipped;

  const ScheduledCounts({
    required this.created,
    required this.skipped,
  });

  factory ScheduledCounts.fromJson(Map<String, dynamic> json) => ScheduledCounts(
        created: (json['created'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        skipped: (json['skipped'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
      );

  Map<String, dynamic> toJson() => {
        'created': created,
        'skipped': skipped,
      };
}

/// One unit of work given to one worker.
class ScheduledWork {
  final int? dockId;
  final DateTime endTime;
  final int id;
  final int loadId;
  /// The pallet, when the unit is a pallet
  final int? palletId;
  /// `shifts.id`
  final int shiftId;
  /// The worker's assignment to the shift (`shift_workers.id`)
  final int shiftWorkerId;
  final DateTime startTime;
  final int workerId;

  const ScheduledWork({
    this.dockId,
    required this.endTime,
    required this.id,
    required this.loadId,
    this.palletId,
    required this.shiftId,
    required this.shiftWorkerId,
    required this.startTime,
    required this.workerId,
  });

  factory ScheduledWork.fromJson(Map<String, dynamic> json) => ScheduledWork(
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        endTime: DateTime.parse(json['endTime'] as String),
        id: (json['id'] as num).toInt(),
        loadId: (json['loadId'] as num).toInt(),
        palletId: json['palletId'] == null ? null : (json['palletId'] as num).toInt(),
        shiftId: (json['shiftId'] as num).toInt(),
        shiftWorkerId: (json['shiftWorkerId'] as num).toInt(),
        startTime: DateTime.parse(json['startTime'] as String),
        workerId: (json['workerId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (dockId != null) 'dockId': dockId,
        'endTime': endTime.toUtc().toIso8601String(),
        'id': id,
        'loadId': loadId,
        if (palletId != null) 'palletId': palletId,
        'shiftId': shiftId,
        'shiftWorkerId': shiftWorkerId,
        'startTime': startTime.toUtc().toIso8601String(),
        'workerId': workerId,
      };
}

/// A serial: where it is, or the customer it went to, and its history.
class Serial {
  final String? customer;
  final int id;
  final int? loadId;
  final String? lotCode;
  final int? lotId;
  final int? orderId;
  final String? orderNumber;
  final String? palletLpn;
  final DateTime? receivedAt;
  final String serial;
  final DateTime? shippedAt;
  final String sku;
  /// EXPECTED, IN_STOCK, PICKED, SHIPPED, RETURNED or SCRAPPED
  final String status;
  final String? storageName;
  final int? warehouseId;

  const Serial({
    this.customer,
    required this.id,
    this.loadId,
    this.lotCode,
    this.lotId,
    this.orderId,
    this.orderNumber,
    this.palletLpn,
    this.receivedAt,
    required this.serial,
    this.shippedAt,
    required this.sku,
    required this.status,
    this.storageName,
    this.warehouseId,
  });

  factory Serial.fromJson(Map<String, dynamic> json) => Serial(
        customer: json['customer'] == null ? null : json['customer'] as String,
        id: (json['id'] as num).toInt(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: json['lotId'] == null ? null : (json['lotId'] as num).toInt(),
        orderId: json['orderId'] == null ? null : (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] == null ? null : json['orderNumber'] as String,
        palletLpn: json['palletLpn'] == null ? null : json['palletLpn'] as String,
        receivedAt: json['receivedAt'] == null ? null : DateTime.parse(json['receivedAt'] as String),
        serial: json['serial'] as String,
        shippedAt: json['shippedAt'] == null ? null : DateTime.parse(json['shippedAt'] as String),
        sku: json['sku'] as String,
        status: json['status'] as String,
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (customer != null) 'customer': customer,
        'id': id,
        if (loadId != null) 'loadId': loadId,
        if (lotCode != null) 'lotCode': lotCode,
        if (lotId != null) 'lotId': lotId,
        if (orderId != null) 'orderId': orderId,
        if (orderNumber != null) 'orderNumber': orderNumber,
        if (palletLpn != null) 'palletLpn': palletLpn,
        if (receivedAt != null) 'receivedAt': receivedAt?.toUtc().toIso8601String(),
        'serial': serial,
        if (shippedAt != null) 'shippedAt': shippedAt?.toUtc().toIso8601String(),
        'sku': sku,
        'status': status,
        if (storageName != null) 'storageName': storageName,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

class SerialCount {
  final int counted;
  final int expected;
  /// Should be there but weren't scanned
  final List<String> missing;
  /// Scanned but not expected there
  final List<String> unexpected;

  const SerialCount({
    required this.counted,
    required this.expected,
    required this.missing,
    required this.unexpected,
  });

  factory SerialCount.fromJson(Map<String, dynamic> json) => SerialCount(
        counted: (json['counted'] as num).toInt(),
        expected: (json['expected'] as num).toInt(),
        missing: (json['missing'] as List<dynamic>).map((e) => e as String).toList(),
        unexpected: (json['unexpected'] as List<dynamic>).map((e) => e as String).toList(),
      );

  Map<String, dynamic> toJson() => {
        'counted': counted,
        'expected': expected,
        'missing': missing,
        'unexpected': unexpected,
      };
}

/// A serial count of a lot or a location: every unit scanned, compared with what should be there.
class SerialCountDto {
  final int? lotId;
  final List<String> serials;
  final int? storageId;

  const SerialCountDto({
    this.lotId,
    required this.serials,
    this.storageId,
  });

  factory SerialCountDto.fromJson(Map<String, dynamic> json) => SerialCountDto(
        lotId: json['lotId'] == null ? null : (json['lotId'] as num).toInt(),
        serials: (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        storageId: json['storageId'] == null ? null : (json['storageId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (lotId != null) 'lotId': lotId,
        'serials': serials,
        if (storageId != null) 'storageId': storageId,
      };
}

class SerialEvent {
  final DateTime? createdAt;
  final int? createdBy;
  final String event;
  final int? lotId;
  final int? refId;
  final String? refType;

  const SerialEvent({
    this.createdAt,
    this.createdBy,
    required this.event,
    this.lotId,
    this.refId,
    this.refType,
  });

  factory SerialEvent.fromJson(Map<String, dynamic> json) => SerialEvent(
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        event: json['event'] as String,
        lotId: json['lotId'] == null ? null : (json['lotId'] as num).toInt(),
        refId: json['refId'] == null ? null : (json['refId'] as num).toInt(),
        refType: json['refType'] == null ? null : json['refType'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'event': event,
        if (lotId != null) 'lotId': lotId,
        if (refId != null) 'refId': refId,
        if (refType != null) 'refType': refType,
      };
}

class SerialHistory {
  final List<SerialEvent> events;
  final Serial serial;

  const SerialHistory({
    required this.events,
    required this.serial,
  });

  factory SerialHistory.fromJson(Map<String, dynamic> json) => SerialHistory(
        events: (json['events'] as List<dynamic>).map((e) => SerialEvent.fromJson(e as Map<String, dynamic>)).toList(),
        serial: Serial.fromJson(json['serial'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'events': events.map((e) => e.toJson()).toList(),
        'serial': serial.toJson(),
      };
}

class SerialTrackingDto {
  /// NONE, OUTBOUND or FULL
  final String serialTracking;

  const SerialTrackingDto({
    required this.serialTracking,
  });

  factory SerialTrackingDto.fromJson(Map<String, dynamic> json) => SerialTrackingDto(
        serialTracking: json['serialTracking'] as String,
      );

  Map<String, dynamic> toJson() => {
        'serialTracking': serialTracking,
      };
}

/// The server's version, and the oldest handheld app build it accepts.
class ServerVersion {
  /// The handheld asks to be updated when its build number is below this
  final int minMobileBuild;
  final String version;

  const ServerVersion({
    required this.minMobileBuild,
    required this.version,
  });

  factory ServerVersion.fromJson(Map<String, dynamic> json) => ServerVersion(
        minMobileBuild: (json['minMobileBuild'] as num).toInt(),
        version: json['version'] as String,
      );

  Map<String, dynamic> toJson() => {
        'minMobileBuild': minMobileBuild,
        'version': version,
      };
}

class Setting {
  final int? id;
  final String name;
  final String value;
  final int warehouseId;

  const Setting({
    this.id,
    required this.name,
    required this.value,
    required this.warehouseId,
  });

  factory Setting.fromJson(Map<String, dynamic> json) => Setting(
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        name: json['name'] as String,
        value: json['value'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (id != null) 'id': id,
        'name': name,
        'value': value,
        'warehouseId': warehouseId,
      };
}

/// A setting to save: global (`warehouseId` 0) or a warehouse's override.
class SettingDto {
  final String name;
  final String value;
  final int? warehouseId;

  const SettingDto({
    required this.name,
    required this.value,
    this.warehouseId,
  });

  factory SettingDto.fromJson(Map<String, dynamic> json) => SettingDto(
        name: json['name'] as String,
        value: json['value'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'name': name,
        'value': value,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

/// A shift with its loads.
class ShiftLoadSchedule {
  final DateTime endTime;
  final List<LoadSchedule> loads;
  /// `YYYY-MM-DD-N`
  final String shiftCode;
  final int shiftId;
  final DateTime startTime;
  final int warehouseId;
  /// How many workers are assigned to the shift
  final int workers;

  const ShiftLoadSchedule({
    required this.endTime,
    required this.loads,
    required this.shiftCode,
    required this.shiftId,
    required this.startTime,
    required this.warehouseId,
    required this.workers,
  });

  factory ShiftLoadSchedule.fromJson(Map<String, dynamic> json) => ShiftLoadSchedule(
        endTime: DateTime.parse(json['endTime'] as String),
        loads: (json['loads'] as List<dynamic>).map((e) => LoadSchedule.fromJson(e as Map<String, dynamic>)).toList(),
        shiftCode: json['shiftCode'] as String,
        shiftId: (json['shiftId'] as num).toInt(),
        startTime: DateTime.parse(json['startTime'] as String),
        warehouseId: (json['warehouseId'] as num).toInt(),
        workers: (json['workers'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'endTime': endTime.toUtc().toIso8601String(),
        'loads': loads.map((e) => e.toJson()).toList(),
        'shiftCode': shiftCode,
        'shiftId': shiftId,
        'startTime': startTime.toUtc().toIso8601String(),
        'warehouseId': warehouseId,
        'workers': workers,
      };
}

/// A shift: what it needs against what it has.
class ShiftPlan {
  final double baselineHours;
  /// The schedule day the shift belongs to (from its id)
  final String date;
  final DateTime endTime;
  /// Scheduled less needed: negative is short
  final double gapHours;
  /// Workers assigned less people needed: negative is short
  final int gapPeople;
  /// Working hours a worker gives the shift: its length less the break
  final double hoursPerWorker;
  /// The shift's id (`shifts.id`)
  final int id;
  final List<KindPlan> kinds;
  /// The larger of the known work and the baseline
  final double neededHours;
  /// 1, 2 or 3
  final int number;
  /// People the needed hours take
  final int peopleNeeded;
  /// Known work
  final double requiredHours;
  final double scheduledHours;
  /// e.g. 2026-12-18-1 (its day, then its number; a night shift starts after midnight)
  final String shiftId;
  final DateTime startTime;
  final int warehouseId;
  /// Workers assigned
  final int workers;

  const ShiftPlan({
    required this.baselineHours,
    required this.date,
    required this.endTime,
    required this.gapHours,
    required this.gapPeople,
    required this.hoursPerWorker,
    required this.id,
    required this.kinds,
    required this.neededHours,
    required this.number,
    required this.peopleNeeded,
    required this.requiredHours,
    required this.scheduledHours,
    required this.shiftId,
    required this.startTime,
    required this.warehouseId,
    required this.workers,
  });

  factory ShiftPlan.fromJson(Map<String, dynamic> json) => ShiftPlan(
        baselineHours: (json['baselineHours'] as num).toDouble(),
        date: json['date'] as String,
        endTime: DateTime.parse(json['endTime'] as String),
        gapHours: (json['gapHours'] as num).toDouble(),
        gapPeople: (json['gapPeople'] as num).toInt(),
        hoursPerWorker: (json['hoursPerWorker'] as num).toDouble(),
        id: (json['id'] as num).toInt(),
        kinds: (json['kinds'] as List<dynamic>).map((e) => KindPlan.fromJson(e as Map<String, dynamic>)).toList(),
        neededHours: (json['neededHours'] as num).toDouble(),
        number: (json['number'] as num).toInt(),
        peopleNeeded: (json['peopleNeeded'] as num).toInt(),
        requiredHours: (json['requiredHours'] as num).toDouble(),
        scheduledHours: (json['scheduledHours'] as num).toDouble(),
        shiftId: json['shiftId'] as String,
        startTime: DateTime.parse(json['startTime'] as String),
        warehouseId: (json['warehouseId'] as num).toInt(),
        workers: (json['workers'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'baselineHours': baselineHours,
        'date': date,
        'endTime': endTime.toUtc().toIso8601String(),
        'gapHours': gapHours,
        'gapPeople': gapPeople,
        'hoursPerWorker': hoursPerWorker,
        'id': id,
        'kinds': kinds.map((e) => e.toJson()).toList(),
        'neededHours': neededHours,
        'number': number,
        'peopleNeeded': peopleNeeded,
        'requiredHours': requiredHours,
        'scheduledHours': scheduledHours,
        'shiftId': shiftId,
        'startTime': startTime.toUtc().toIso8601String(),
        'warehouseId': warehouseId,
        'workers': workers,
      };
}

class ShipmentNotice {
  final int? carrierCompanyId;
  final String? carrierName;
  final int loadId;
  final List<ShippedOrder> orders;
  /// What shipped on load lines without an order
  final List<ShippedLine> otherLines;
  final String? referenceNumber;
  final int schemaVersion;
  final String? sealNumber;
  final DateTime? shippedAt;
  /// From the truck's gate visit, if it was checked in
  final String? trailerNumber;
  final int warehouseId;

  const ShipmentNotice({
    this.carrierCompanyId,
    this.carrierName,
    required this.loadId,
    required this.orders,
    required this.otherLines,
    this.referenceNumber,
    required this.schemaVersion,
    this.sealNumber,
    this.shippedAt,
    this.trailerNumber,
    required this.warehouseId,
  });

  factory ShipmentNotice.fromJson(Map<String, dynamic> json) => ShipmentNotice(
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        loadId: (json['loadId'] as num).toInt(),
        orders: (json['orders'] as List<dynamic>).map((e) => ShippedOrder.fromJson(e as Map<String, dynamic>)).toList(),
        otherLines: (json['otherLines'] as List<dynamic>).map((e) => ShippedLine.fromJson(e as Map<String, dynamic>)).toList(),
        referenceNumber: json['referenceNumber'] == null ? null : json['referenceNumber'] as String,
        schemaVersion: (json['schemaVersion'] as num).toInt(),
        sealNumber: json['sealNumber'] == null ? null : json['sealNumber'] as String,
        shippedAt: json['shippedAt'] == null ? null : DateTime.parse(json['shippedAt'] as String),
        trailerNumber: json['trailerNumber'] == null ? null : json['trailerNumber'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (carrierName != null) 'carrierName': carrierName,
        'loadId': loadId,
        'orders': orders.map((e) => e.toJson()).toList(),
        'otherLines': otherLines.map((e) => e.toJson()).toList(),
        if (referenceNumber != null) 'referenceNumber': referenceNumber,
        'schemaVersion': schemaVersion,
        if (sealNumber != null) 'sealNumber': sealNumber,
        if (shippedAt != null) 'shippedAt': shippedAt?.toUtc().toIso8601String(),
        if (trailerNumber != null) 'trailerNumber': trailerNumber,
        'warehouseId': warehouseId,
      };
}

class ShippedCarton {
  final List<ShippedCartonItem> contents;
  final double? height;
  final double? length;
  /// The parcel carrier and service, when the carton has a parcel label (design.md §17.9)
  final String? parcelCarrier;
  final String? parcelService;
  final String? sscc;
  final String? trackingNumber;
  final double? weight;
  final double? width;

  const ShippedCarton({
    required this.contents,
    this.height,
    this.length,
    this.parcelCarrier,
    this.parcelService,
    this.sscc,
    this.trackingNumber,
    this.weight,
    this.width,
  });

  factory ShippedCarton.fromJson(Map<String, dynamic> json) => ShippedCarton(
        contents: (json['contents'] as List<dynamic>).map((e) => ShippedCartonItem.fromJson(e as Map<String, dynamic>)).toList(),
        height: json['height'] == null ? null : (json['height'] as num).toDouble(),
        length: json['length'] == null ? null : (json['length'] as num).toDouble(),
        parcelCarrier: json['parcelCarrier'] == null ? null : json['parcelCarrier'] as String,
        parcelService: json['parcelService'] == null ? null : json['parcelService'] as String,
        sscc: json['sscc'] == null ? null : json['sscc'] as String,
        trackingNumber: json['trackingNumber'] == null ? null : json['trackingNumber'] as String,
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
        width: json['width'] == null ? null : (json['width'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'contents': contents.map((e) => e.toJson()).toList(),
        if (height != null) 'height': height,
        if (length != null) 'length': length,
        if (parcelCarrier != null) 'parcelCarrier': parcelCarrier,
        if (parcelService != null) 'parcelService': parcelService,
        if (sscc != null) 'sscc': sscc,
        if (trackingNumber != null) 'trackingNumber': trackingNumber,
        if (weight != null) 'weight': weight,
        if (width != null) 'width': width,
      };
}

class ShippedCartonItem {
  final int lotId;
  final int qty;
  final String sku;

  const ShippedCartonItem({
    required this.lotId,
    required this.qty,
    required this.sku,
  });

  factory ShippedCartonItem.fromJson(Map<String, dynamic> json) => ShippedCartonItem(
        lotId: (json['lotId'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'lotId': lotId,
        'qty': qty,
        'sku': sku,
      };
}

class ShippedLine {
  final int? lineNumber;
  final List<ShippedLot> lots;
  /// Null for a load line without an order
  final int? orderLineId;
  final int? qtyOrdered;
  /// Base units on this load
  final int qtyShipped;
  /// Shipped on this and earlier loads
  final int? qtyShippedTotal;
  final String sku;

  const ShippedLine({
    this.lineNumber,
    required this.lots,
    this.orderLineId,
    this.qtyOrdered,
    required this.qtyShipped,
    this.qtyShippedTotal,
    required this.sku,
  });

  factory ShippedLine.fromJson(Map<String, dynamic> json) => ShippedLine(
        lineNumber: json['lineNumber'] == null ? null : (json['lineNumber'] as num).toInt(),
        lots: (json['lots'] as List<dynamic>).map((e) => ShippedLot.fromJson(e as Map<String, dynamic>)).toList(),
        orderLineId: json['orderLineId'] == null ? null : (json['orderLineId'] as num).toInt(),
        qtyOrdered: json['qtyOrdered'] == null ? null : (json['qtyOrdered'] as num).toInt(),
        qtyShipped: (json['qtyShipped'] as num).toInt(),
        qtyShippedTotal: json['qtyShippedTotal'] == null ? null : (json['qtyShippedTotal'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (lineNumber != null) 'lineNumber': lineNumber,
        'lots': lots.map((e) => e.toJson()).toList(),
        if (orderLineId != null) 'orderLineId': orderLineId,
        if (qtyOrdered != null) 'qtyOrdered': qtyOrdered,
        'qtyShipped': qtyShipped,
        if (qtyShippedTotal != null) 'qtyShippedTotal': qtyShippedTotal,
        'sku': sku,
      };
}

class ShippedLot {
  final DateTime? bestBy;
  final int lotId;
  final String? lotScanCode;
  final int qty;

  const ShippedLot({
    this.bestBy,
    required this.lotId,
    this.lotScanCode,
    required this.qty,
  });

  factory ShippedLot.fromJson(Map<String, dynamic> json) => ShippedLot(
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        lotId: (json['lotId'] as num).toInt(),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        'lotId': lotId,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        'qty': qty,
      };
}

class ShippedOrder {
  final List<ShippedCarton> cartons;
  final String? customerPo;
  final List<ShippedLine> lines;
  final int orderId;
  final String orderNumber;
  /// The order's status after this shipment: SHIPPED, or PARTIALLY_SHIPPED
  final String status;

  const ShippedOrder({
    required this.cartons,
    this.customerPo,
    required this.lines,
    required this.orderId,
    required this.orderNumber,
    required this.status,
  });

  factory ShippedOrder.fromJson(Map<String, dynamic> json) => ShippedOrder(
        cartons: (json['cartons'] as List<dynamic>).map((e) => ShippedCarton.fromJson(e as Map<String, dynamic>)).toList(),
        customerPo: json['customerPo'] == null ? null : json['customerPo'] as String,
        lines: (json['lines'] as List<dynamic>).map((e) => ShippedLine.fromJson(e as Map<String, dynamic>)).toList(),
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        'cartons': cartons.map((e) => e.toJson()).toList(),
        if (customerPo != null) 'customerPo': customerPo,
        'lines': lines.map((e) => e.toJson()).toList(),
        'orderId': orderId,
        'orderNumber': orderNumber,
        'status': status,
      };
}

class ShortPickResult {
  /// How much was found and picked
  final int foundQty;
  /// New picks (and tasks) for the missing quantity from other lots
  final List<Pick> reallocated;
  /// How much was missing
  final int shortQty;
  /// What still couldn't be allocated on the load
  final int stillShort;
  final PickTask task;

  const ShortPickResult({
    required this.foundQty,
    required this.reallocated,
    required this.shortQty,
    required this.stillShort,
    required this.task,
  });

  factory ShortPickResult.fromJson(Map<String, dynamic> json) => ShortPickResult(
        foundQty: (json['foundQty'] as num).toInt(),
        reallocated: (json['reallocated'] as List<dynamic>).map((e) => Pick.fromJson(e as Map<String, dynamic>)).toList(),
        shortQty: (json['shortQty'] as num).toInt(),
        stillShort: (json['stillShort'] as num).toInt(),
        task: PickTask.fromJson(json['task'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'foundQty': foundQty,
        'reallocated': reallocated.map((e) => e.toJson()).toList(),
        'shortQty': shortQty,
        'stillShort': stillShort,
        'task': task.toJson(),
      };
}

/// Less was found than the task asks for.
class ShortTaskDto {
  /// The location's scan code, checked as for a confirm
  final String locationScan;
  /// Base units found and picked (0 to one less than the task's quantity)
  final int qty;
  /// Why (e.g. "Location empty", "Damaged")
  final String reason;
  /// Also schedule a count of the location today
  final bool? recount;
  /// For a serialized item: the serials of the units found
  final List<String>? serials;
  /// Where the found quantity goes; needed when `qty` is above 0
  final String? toScanCode;

  const ShortTaskDto({
    required this.locationScan,
    required this.qty,
    required this.reason,
    this.recount,
    this.serials,
    this.toScanCode,
  });

  factory ShortTaskDto.fromJson(Map<String, dynamic> json) => ShortTaskDto(
        locationScan: json['locationScan'] as String,
        qty: (json['qty'] as num).toInt(),
        reason: json['reason'] as String,
        recount: json['recount'] == null ? null : json['recount'] as bool,
        serials: json['serials'] == null ? null : (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        toScanCode: json['toScanCode'] == null ? null : json['toScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'locationScan': locationScan,
        'qty': qty,
        'reason': reason,
        if (recount != null) 'recount': recount,
        if (serials != null) 'serials': serials,
        if (toScanCode != null) 'toScanCode': toScanCode,
      };
}

class Shortage {
  /// The line was shortened to what was allocated; the rest of the order line can be planned again
  final bool backordered;
  final int loadLineId;
  /// The order the line is for, if any
  final int? orderId;
  final String? orderNumber;
  /// How much of the line couldn't be allocated
  final int qty;
  /// Why nothing was allocated, when it isn't simply a lack of stock (e.g. the order is on hold)
  final String? reason;
  final String sku;

  const Shortage({
    required this.backordered,
    required this.loadLineId,
    this.orderId,
    this.orderNumber,
    required this.qty,
    this.reason,
    required this.sku,
  });

  factory Shortage.fromJson(Map<String, dynamic> json) => Shortage(
        backordered: json['backordered'] as bool,
        loadLineId: (json['loadLineId'] as num).toInt(),
        orderId: json['orderId'] == null ? null : (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] == null ? null : json['orderNumber'] as String,
        qty: (json['qty'] as num).toInt(),
        reason: json['reason'] == null ? null : json['reason'] as String,
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'backordered': backordered,
        'loadLineId': loadLineId,
        if (orderId != null) 'orderId': orderId,
        if (orderNumber != null) 'orderNumber': orderNumber,
        'qty': qty,
        if (reason != null) 'reason': reason,
        'sku': sku,
      };
}

/// A SKU's ledger: balances per warehouse and the latest rows (newest first) with the running
/// balance in their warehouse after each.
class SkuLedger {
  final List<LedgerBalance> balances;
  final String sku;
  final List<InventoryTransaction> transactions;

  const SkuLedger({
    required this.balances,
    required this.sku,
    required this.transactions,
  });

  factory SkuLedger.fromJson(Map<String, dynamic> json) => SkuLedger(
        balances: (json['balances'] as List<dynamic>).map((e) => LedgerBalance.fromJson(e as Map<String, dynamic>)).toList(),
        sku: json['sku'] as String,
        transactions: (json['transactions'] as List<dynamic>).map((e) => InventoryTransaction.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'balances': balances.map((e) => e.toJson()).toList(),
        'sku': sku,
        'transactions': transactions.map((e) => e.toJson()).toList(),
      };
}

/// Where a generated location sits in its object.
class SlotRef {
  final int bay;
  final int level;
  final int position;

  const SlotRef({
    required this.bay,
    required this.level,
    required this.position,
  });

  factory SlotRef.fromJson(Map<String, dynamic> json) => SlotRef(
        bay: (json['bay'] as num).toInt(),
        level: (json['level'] as num).toInt(),
        position: (json['position'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'bay': bay,
        'level': level,
        'position': position,
      };
}

/// The settings a run uses.
class SlotSettings {
  final double goldenZoneMax;
  /// Shelf heights from `goldenZoneMin` to `goldenZoneMax` are the golden zone (waist height)
  final double goldenZoneMin;
  /// Travel cost added per unit of height outside the golden zone
  final double goldenZoneWeight;
  /// Items heavier than this (per base unit) only go at or below the golden zone
  final double heavyItemWeight;
  final int maxMoves;
  /// A run is refused when fewer of the candidate locations have a travel cost
  final int minCoveragePct;
  /// Moves saving less (picks × travel) are left out
  final double minSaving;

  const SlotSettings({
    required this.goldenZoneMax,
    required this.goldenZoneMin,
    required this.goldenZoneWeight,
    required this.heavyItemWeight,
    required this.maxMoves,
    required this.minCoveragePct,
    required this.minSaving,
  });

  factory SlotSettings.fromJson(Map<String, dynamic> json) => SlotSettings(
        goldenZoneMax: (json['goldenZoneMax'] as num).toDouble(),
        goldenZoneMin: (json['goldenZoneMin'] as num).toDouble(),
        goldenZoneWeight: (json['goldenZoneWeight'] as num).toDouble(),
        heavyItemWeight: (json['heavyItemWeight'] as num).toDouble(),
        maxMoves: (json['maxMoves'] as num).toInt(),
        minCoveragePct: (json['minCoveragePct'] as num).toInt(),
        minSaving: (json['minSaving'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'goldenZoneMax': goldenZoneMax,
        'goldenZoneMin': goldenZoneMin,
        'goldenZoneWeight': goldenZoneWeight,
        'heavyItemWeight': heavyItemWeight,
        'maxMoves': maxMoves,
        'minCoveragePct': minCoveragePct,
        'minSaving': minSaving,
      };
}

/// A proposed (or done) move.
class SlottingMove {
  final String? abcClass;
  final int doneTasks;
  final int? faceId;
  final double fromCost;
  final String fromName;
  final int fromStorageId;
  final int id;
  final String? itemName;
  /// Its MOVE tasks still to do
  final int openTasks;
  final String? phase;
  final int qty;
  final String reason;
  final int runId;
  final String? skipReason;
  final String sku;
  /// PROPOSED, ACCEPTED, REJECTED, TASKED, DONE or SKIPPED
  final String status;
  final int? swapWithMoveId;
  final double toCost;
  final String toName;
  final int toStorageId;
  /// Picks × travel saved over a velocity window (on the faster of a swap pair)
  final double travelSaving;
  /// Pick lines in the velocity window
  final double velocity;
  final String? viaName;
  /// The temporary location a swap goes through
  final int? viaStorageId;

  const SlottingMove({
    this.abcClass,
    required this.doneTasks,
    this.faceId,
    required this.fromCost,
    required this.fromName,
    required this.fromStorageId,
    required this.id,
    this.itemName,
    required this.openTasks,
    this.phase,
    required this.qty,
    required this.reason,
    required this.runId,
    this.skipReason,
    required this.sku,
    required this.status,
    this.swapWithMoveId,
    required this.toCost,
    required this.toName,
    required this.toStorageId,
    required this.travelSaving,
    required this.velocity,
    this.viaName,
    this.viaStorageId,
  });

  factory SlottingMove.fromJson(Map<String, dynamic> json) => SlottingMove(
        abcClass: json['abcClass'] == null ? null : json['abcClass'] as String,
        doneTasks: (json['doneTasks'] as num).toInt(),
        faceId: json['faceId'] == null ? null : (json['faceId'] as num).toInt(),
        fromCost: (json['fromCost'] as num).toDouble(),
        fromName: json['fromName'] as String,
        fromStorageId: (json['fromStorageId'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        openTasks: (json['openTasks'] as num).toInt(),
        phase: json['phase'] == null ? null : json['phase'] as String,
        qty: (json['qty'] as num).toInt(),
        reason: json['reason'] as String,
        runId: (json['runId'] as num).toInt(),
        skipReason: json['skipReason'] == null ? null : json['skipReason'] as String,
        sku: json['sku'] as String,
        status: json['status'] as String,
        swapWithMoveId: json['swapWithMoveId'] == null ? null : (json['swapWithMoveId'] as num).toInt(),
        toCost: (json['toCost'] as num).toDouble(),
        toName: json['toName'] as String,
        toStorageId: (json['toStorageId'] as num).toInt(),
        travelSaving: (json['travelSaving'] as num).toDouble(),
        velocity: (json['velocity'] as num).toDouble(),
        viaName: json['viaName'] == null ? null : json['viaName'] as String,
        viaStorageId: json['viaStorageId'] == null ? null : (json['viaStorageId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (abcClass != null) 'abcClass': abcClass,
        'doneTasks': doneTasks,
        if (faceId != null) 'faceId': faceId,
        'fromCost': fromCost,
        'fromName': fromName,
        'fromStorageId': fromStorageId,
        'id': id,
        if (itemName != null) 'itemName': itemName,
        'openTasks': openTasks,
        if (phase != null) 'phase': phase,
        'qty': qty,
        'reason': reason,
        'runId': runId,
        if (skipReason != null) 'skipReason': skipReason,
        'sku': sku,
        'status': status,
        if (swapWithMoveId != null) 'swapWithMoveId': swapWithMoveId,
        'toCost': toCost,
        'toName': toName,
        'toStorageId': toStorageId,
        'travelSaving': travelSaving,
        'velocity': velocity,
        if (viaName != null) 'viaName': viaName,
        if (viaStorageId != null) 'viaStorageId': viaStorageId,
      };
}

/// A slotting run.
class SlottingRun {
  final String? appliedAt;
  /// … if every proposed move is made
  final double? costAfter;
  /// Average travel cost per pick, weighted by velocity
  final double? costBefore;
  /// MAP or SEQUENCE
  final String costMode;
  final String createdAt;
  final String? createdByName;
  final double expectedSaving;
  final double? goldenAAfter;
  /// % of A picks from golden zone locations
  final double? goldenABefore;
  final int id;
  final int moves;
  final int movesDone;
  final int movesTasked;
  final String? note;
  final List<SlottingMove> proposed;
  /// PICK_FACES or ALL
  final String scope;
  final SlotSettings? settings;
  /// DRAFT, APPLIED or DISCARDED
  final String status;
  final int warehouseId;

  const SlottingRun({
    this.appliedAt,
    this.costAfter,
    this.costBefore,
    required this.costMode,
    required this.createdAt,
    this.createdByName,
    required this.expectedSaving,
    this.goldenAAfter,
    this.goldenABefore,
    required this.id,
    required this.moves,
    required this.movesDone,
    required this.movesTasked,
    this.note,
    required this.proposed,
    required this.scope,
    this.settings,
    required this.status,
    required this.warehouseId,
  });

  factory SlottingRun.fromJson(Map<String, dynamic> json) => SlottingRun(
        appliedAt: json['appliedAt'] == null ? null : json['appliedAt'] as String,
        costAfter: json['costAfter'] == null ? null : (json['costAfter'] as num).toDouble(),
        costBefore: json['costBefore'] == null ? null : (json['costBefore'] as num).toDouble(),
        costMode: json['costMode'] as String,
        createdAt: json['createdAt'] as String,
        createdByName: json['createdByName'] == null ? null : json['createdByName'] as String,
        expectedSaving: (json['expectedSaving'] as num).toDouble(),
        goldenAAfter: json['goldenAAfter'] == null ? null : (json['goldenAAfter'] as num).toDouble(),
        goldenABefore: json['goldenABefore'] == null ? null : (json['goldenABefore'] as num).toDouble(),
        id: (json['id'] as num).toInt(),
        moves: (json['moves'] as num).toInt(),
        movesDone: (json['movesDone'] as num).toInt(),
        movesTasked: (json['movesTasked'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        proposed: (json['proposed'] as List<dynamic>).map((e) => SlottingMove.fromJson(e as Map<String, dynamic>)).toList(),
        scope: json['scope'] as String,
        settings: json['settings'] == null ? null : SlotSettings.fromJson(json['settings'] as Map<String, dynamic>),
        status: json['status'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (appliedAt != null) 'appliedAt': appliedAt,
        if (costAfter != null) 'costAfter': costAfter,
        if (costBefore != null) 'costBefore': costBefore,
        'costMode': costMode,
        'createdAt': createdAt,
        if (createdByName != null) 'createdByName': createdByName,
        'expectedSaving': expectedSaving,
        if (goldenAAfter != null) 'goldenAAfter': goldenAAfter,
        if (goldenABefore != null) 'goldenABefore': goldenABefore,
        'id': id,
        'moves': moves,
        'movesDone': movesDone,
        'movesTasked': movesTasked,
        if (note != null) 'note': note,
        'proposed': proposed.map((e) => e.toJson()).toList(),
        'scope': scope,
        if (settings != null) 'settings': settings?.toJson(),
        'status': status,
        'warehouseId': warehouseId,
      };
}

class SlottingRunDto {
  /// PICK_FACES (default) or ALL
  final String? scope;
  final int warehouseId;

  const SlottingRunDto({
    this.scope,
    required this.warehouseId,
  });

  factory SlottingRunDto.fromJson(Map<String, dynamic> json) => SlottingRunDto(
        scope: json['scope'] == null ? null : json['scope'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (scope != null) 'scope': scope,
        'warehouseId': warehouseId,
      };
}

class SnapshotDto {
  final int warehouseId;

  const SnapshotDto({
    required this.warehouseId,
  });

  factory SnapshotDto.fromJson(Map<String, dynamic> json) => SnapshotDto(
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'warehouseId': warehouseId,
      };
}

class SnapshotResult {
  /// REGION_NEARLY_FULL exceptions raised
  final int alerts;
  /// Region and type rows stored for today
  final int rows;

  const SnapshotResult({
    required this.alerts,
    required this.rows,
  });

  factory SnapshotResult.fromJson(Map<String, dynamic> json) => SnapshotResult(
        alerts: (json['alerts'] as num).toInt(),
        rows: (json['rows'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'alerts': alerts,
        'rows': rows,
      };
}

/// A day of the trend.
class SpaceDay {
  final double cubeCapacity;
  final double? cubePct;
  final int cubeUnknownUnits;
  final double cubeUsed;
  final int locations;
  final int locationsEmpty;
  final int positionsCapacity;
  final double? positionsPct;
  final int positionsUsed;
  final String snapshotOn;
  final double weightUsed;

  const SpaceDay({
    required this.cubeCapacity,
    this.cubePct,
    required this.cubeUnknownUnits,
    required this.cubeUsed,
    required this.locations,
    required this.locationsEmpty,
    required this.positionsCapacity,
    this.positionsPct,
    required this.positionsUsed,
    required this.snapshotOn,
    required this.weightUsed,
  });

  factory SpaceDay.fromJson(Map<String, dynamic> json) => SpaceDay(
        cubeCapacity: (json['cubeCapacity'] as num).toDouble(),
        cubePct: json['cubePct'] == null ? null : (json['cubePct'] as num).toDouble(),
        cubeUnknownUnits: (json['cubeUnknownUnits'] as num).toInt(),
        cubeUsed: (json['cubeUsed'] as num).toDouble(),
        locations: (json['locations'] as num).toInt(),
        locationsEmpty: (json['locationsEmpty'] as num).toInt(),
        positionsCapacity: (json['positionsCapacity'] as num).toInt(),
        positionsPct: json['positionsPct'] == null ? null : (json['positionsPct'] as num).toDouble(),
        positionsUsed: (json['positionsUsed'] as num).toInt(),
        snapshotOn: json['snapshotOn'] as String,
        weightUsed: (json['weightUsed'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'cubeCapacity': cubeCapacity,
        if (cubePct != null) 'cubePct': cubePct,
        'cubeUnknownUnits': cubeUnknownUnits,
        'cubeUsed': cubeUsed,
        'locations': locations,
        'locationsEmpty': locationsEmpty,
        'positionsCapacity': positionsCapacity,
        if (positionsPct != null) 'positionsPct': positionsPct,
        'positionsUsed': positionsUsed,
        'snapshotOn': snapshotOn,
        'weightUsed': weightUsed,
      };
}

/// Use summed over a group of locations.
class SpaceGroup {
  final double cubeCapacity;
  /// % of cube used; null when no location has a known size
  final double? cubePct;
  final int cubeUnknownUnits;
  /// Stock volume in the locations whose size is known
  final double cubeUsed;
  /// The region, the type, or the location's name, by `groupBy`; null for the warehouse
  final String? key;
  final int locations;
  final int locationsEmpty;
  /// Locations without a shelf size (left out of `cubeCapacity`)
  final int locationsUnknownSize;
  final int positionsCapacity;
  /// % of positions used; null without capacity
  final double? positionsPct;
  final int positionsUsed;
  final int weightUnknownUnits;
  final double weightUsed;

  const SpaceGroup({
    required this.cubeCapacity,
    this.cubePct,
    required this.cubeUnknownUnits,
    required this.cubeUsed,
    this.key,
    required this.locations,
    required this.locationsEmpty,
    required this.locationsUnknownSize,
    required this.positionsCapacity,
    this.positionsPct,
    required this.positionsUsed,
    required this.weightUnknownUnits,
    required this.weightUsed,
  });

  factory SpaceGroup.fromJson(Map<String, dynamic> json) => SpaceGroup(
        cubeCapacity: (json['cubeCapacity'] as num).toDouble(),
        cubePct: json['cubePct'] == null ? null : (json['cubePct'] as num).toDouble(),
        cubeUnknownUnits: (json['cubeUnknownUnits'] as num).toInt(),
        cubeUsed: (json['cubeUsed'] as num).toDouble(),
        key: json['key'] == null ? null : json['key'] as String,
        locations: (json['locations'] as num).toInt(),
        locationsEmpty: (json['locationsEmpty'] as num).toInt(),
        locationsUnknownSize: (json['locationsUnknownSize'] as num).toInt(),
        positionsCapacity: (json['positionsCapacity'] as num).toInt(),
        positionsPct: json['positionsPct'] == null ? null : (json['positionsPct'] as num).toDouble(),
        positionsUsed: (json['positionsUsed'] as num).toInt(),
        weightUnknownUnits: (json['weightUnknownUnits'] as num).toInt(),
        weightUsed: (json['weightUsed'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'cubeCapacity': cubeCapacity,
        if (cubePct != null) 'cubePct': cubePct,
        'cubeUnknownUnits': cubeUnknownUnits,
        'cubeUsed': cubeUsed,
        if (key != null) 'key': key,
        'locations': locations,
        'locationsEmpty': locationsEmpty,
        'locationsUnknownSize': locationsUnknownSize,
        'positionsCapacity': positionsCapacity,
        if (positionsPct != null) 'positionsPct': positionsPct,
        'positionsUsed': positionsUsed,
        'weightUnknownUnits': weightUnknownUnits,
        'weightUsed': weightUsed,
      };
}

/// Whether single sign-on is on, for the login page.
class SsoConfig {
  final bool enabled;
  final String? label;

  const SsoConfig({
    required this.enabled,
    this.label,
  });

  factory SsoConfig.fromJson(Map<String, dynamic> json) => SsoConfig(
        enabled: json['enabled'] as bool,
        label: json['label'] == null ? null : json['label'] as String,
      );

  Map<String, dynamic> toJson() => {
        'enabled': enabled,
        if (label != null) 'label': label,
      };
}

class StartClusterDto {
  /// The empty totes on the cart, in order; one order goes into each
  final List<String> totes;
  final int warehouseId;

  const StartClusterDto({
    required this.totes,
    required this.warehouseId,
  });

  factory StartClusterDto.fromJson(Map<String, dynamic> json) => StartClusterDto(
        totes: (json['totes'] as List<dynamic>).map((e) => e as String).toList(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'totes': totes,
        'warehouseId': warehouseId,
      };
}

class Storage {
  final bool? active;
  /// How many pallets the space holds (default 1)
  final int? capacity;
  final DateTime? createdAt;
  final int? createdBy;
  final int? id;
  /// Height of the shelf floor above the ground, in the shelf sizes' units (slotting's golden zone, design.md §20.3)
  final double? levelHeight;
  final int? mapHeight;
  final int? mapWidth;
  /// Where the space is drawn on the warehouse map, in inches from the top-left corner
  final int? mapX;
  final int? mapY;
  /// The most weight the location takes; none means not checked
  final double? maxWeight;
  final String name;
  final String scanCode;
  final double? shelfDepth;
  final double? shelfHeight;
  final double? shelfWidth;
  /// False keeps slotting from using the location (default true)
  final bool? slottable;
  final String spaceType;
  /// The putaway region this space belongs to
  final String? storageRegion;
  final double? temperture;
  final DateTime? updatedAt;
  final int? updatedBy;
  final int warehouseId;

  const Storage({
    this.active,
    this.capacity,
    this.createdAt,
    this.createdBy,
    this.id,
    this.levelHeight,
    this.mapHeight,
    this.mapWidth,
    this.mapX,
    this.mapY,
    this.maxWeight,
    required this.name,
    required this.scanCode,
    this.shelfDepth,
    this.shelfHeight,
    this.shelfWidth,
    this.slottable,
    required this.spaceType,
    this.storageRegion,
    this.temperture,
    this.updatedAt,
    this.updatedBy,
    required this.warehouseId,
  });

  factory Storage.fromJson(Map<String, dynamic> json) => Storage(
        active: json['active'] == null ? null : json['active'] as bool,
        capacity: json['capacity'] == null ? null : (json['capacity'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        levelHeight: json['levelHeight'] == null ? null : (json['levelHeight'] as num).toDouble(),
        mapHeight: json['mapHeight'] == null ? null : (json['mapHeight'] as num).toInt(),
        mapWidth: json['mapWidth'] == null ? null : (json['mapWidth'] as num).toInt(),
        mapX: json['mapX'] == null ? null : (json['mapX'] as num).toInt(),
        mapY: json['mapY'] == null ? null : (json['mapY'] as num).toInt(),
        maxWeight: json['maxWeight'] == null ? null : (json['maxWeight'] as num).toDouble(),
        name: json['name'] as String,
        scanCode: json['scanCode'] as String,
        shelfDepth: json['shelfDepth'] == null ? null : (json['shelfDepth'] as num).toDouble(),
        shelfHeight: json['shelfHeight'] == null ? null : (json['shelfHeight'] as num).toDouble(),
        shelfWidth: json['shelfWidth'] == null ? null : (json['shelfWidth'] as num).toDouble(),
        slottable: json['slottable'] == null ? null : json['slottable'] as bool,
        spaceType: json['spaceType'] as String,
        storageRegion: json['storageRegion'] == null ? null : json['storageRegion'] as String,
        temperture: json['temperture'] == null ? null : (json['temperture'] as num).toDouble(),
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (capacity != null) 'capacity': capacity,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        if (id != null) 'id': id,
        if (levelHeight != null) 'levelHeight': levelHeight,
        if (mapHeight != null) 'mapHeight': mapHeight,
        if (mapWidth != null) 'mapWidth': mapWidth,
        if (mapX != null) 'mapX': mapX,
        if (mapY != null) 'mapY': mapY,
        if (maxWeight != null) 'maxWeight': maxWeight,
        'name': name,
        'scanCode': scanCode,
        if (shelfDepth != null) 'shelfDepth': shelfDepth,
        if (shelfHeight != null) 'shelfHeight': shelfHeight,
        if (shelfWidth != null) 'shelfWidth': shelfWidth,
        if (slottable != null) 'slottable': slottable,
        'spaceType': spaceType,
        if (storageRegion != null) 'storageRegion': storageRegion,
        if (temperture != null) 'temperture': temperture,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'warehouseId': warehouseId,
      };
}

/// A storage space and how full it is.
class StorageLocation {
  /// How many pallets it holds
  final int capacity;
  final int id;
  final String name;
  /// How many pallets are stored in it now
  final int occupied;
  final String scanCode;
  /// SHELF, RACK, FLOOR, CROSS_DOCK or QUARANTINE
  final String? spaceType;
  final String? storageRegion;
  final double? temperature;
  final int warehouseId;

  const StorageLocation({
    required this.capacity,
    required this.id,
    required this.name,
    required this.occupied,
    required this.scanCode,
    this.spaceType,
    this.storageRegion,
    this.temperature,
    required this.warehouseId,
  });

  factory StorageLocation.fromJson(Map<String, dynamic> json) => StorageLocation(
        capacity: (json['capacity'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        name: json['name'] as String,
        occupied: (json['occupied'] as num).toInt(),
        scanCode: json['scanCode'] as String,
        spaceType: json['spaceType'] == null ? null : json['spaceType'] as String,
        storageRegion: json['storageRegion'] == null ? null : json['storageRegion'] as String,
        temperature: json['temperature'] == null ? null : (json['temperature'] as num).toDouble(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'capacity': capacity,
        'id': id,
        'name': name,
        'occupied': occupied,
        'scanCode': scanCode,
        if (spaceType != null) 'spaceType': spaceType,
        if (storageRegion != null) 'storageRegion': storageRegion,
        if (temperature != null) 'temperature': temperature,
        'warehouseId': warehouseId,
      };
}

/// A submitted count: every lot in the location, counted.
class SubmitCountDto {
  final List<CountedLotDto> lines;
  final String? notes;

  const SubmitCountDto({
    required this.lines,
    this.notes,
  });

  factory SubmitCountDto.fromJson(Map<String, dynamic> json) => SubmitCountDto(
        lines: (json['lines'] as List<dynamic>).map((e) => CountedLotDto.fromJson(e as Map<String, dynamic>)).toList(),
        notes: json['notes'] == null ? null : json['notes'] as String,
      );

  Map<String, dynamic> toJson() => {
        'lines': lines.map((e) => e.toJson()).toList(),
        if (notes != null) 'notes': notes,
      };
}

/// A user's subscription.
class Subscription {
  /// IN_APP, EMAIL or WEBHOOK
  final String channel;
  final int id;
  /// The last email or webhook delivery: SENT or FAILED, and why
  final String? lastDelivery;
  /// 0 = errors only, 1 = errors and warnings
  final int maxLevel;
  /// The email address or webhook URL
  final String? target;
  final int userId;
  /// 0 = every warehouse
  final int warehouseId;

  const Subscription({
    required this.channel,
    required this.id,
    this.lastDelivery,
    required this.maxLevel,
    this.target,
    required this.userId,
    required this.warehouseId,
  });

  factory Subscription.fromJson(Map<String, dynamic> json) => Subscription(
        channel: json['channel'] as String,
        id: (json['id'] as num).toInt(),
        lastDelivery: json['lastDelivery'] == null ? null : json['lastDelivery'] as String,
        maxLevel: (json['maxLevel'] as num).toInt(),
        target: json['target'] == null ? null : json['target'] as String,
        userId: (json['userId'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'channel': channel,
        'id': id,
        if (lastDelivery != null) 'lastDelivery': lastDelivery,
        'maxLevel': maxLevel,
        if (target != null) 'target': target,
        'userId': userId,
        'warehouseId': warehouseId,
      };
}

/// A new subscription.
class SubscriptionDto {
  final String channel;
  final int? maxLevel;
  final String? target;
  final int? warehouseId;

  const SubscriptionDto({
    required this.channel,
    this.maxLevel,
    this.target,
    this.warehouseId,
  });

  factory SubscriptionDto.fromJson(Map<String, dynamic> json) => SubscriptionDto(
        channel: json['channel'] as String,
        maxLevel: json['maxLevel'] == null ? null : (json['maxLevel'] as num).toInt(),
        target: json['target'] == null ? null : json['target'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'channel': channel,
        if (maxLevel != null) 'maxLevel': maxLevel,
        if (target != null) 'target': target,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

class SuggestedCarton {
  /// None when one unit is too big for every carton type
  final int? cartonTypeId;
  final String? cartonTypeName;
  final List<SuggestedItem> items;
  /// Items plus the box, when every item has a weight
  final double? weight;

  const SuggestedCarton({
    this.cartonTypeId,
    this.cartonTypeName,
    required this.items,
    this.weight,
  });

  factory SuggestedCarton.fromJson(Map<String, dynamic> json) => SuggestedCarton(
        cartonTypeId: json['cartonTypeId'] == null ? null : (json['cartonTypeId'] as num).toInt(),
        cartonTypeName: json['cartonTypeName'] == null ? null : json['cartonTypeName'] as String,
        items: (json['items'] as List<dynamic>).map((e) => SuggestedItem.fromJson(e as Map<String, dynamic>)).toList(),
        weight: json['weight'] == null ? null : (json['weight'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        if (cartonTypeId != null) 'cartonTypeId': cartonTypeId,
        if (cartonTypeName != null) 'cartonTypeName': cartonTypeName,
        'items': items.map((e) => e.toJson()).toList(),
        if (weight != null) 'weight': weight,
      };
}

class SuggestedItem {
  final int qty;
  final String sku;

  const SuggestedItem({
    required this.qty,
    required this.sku,
  });

  factory SuggestedItem.fromJson(Map<String, dynamic> json) => SuggestedItem(
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'qty': qty,
        'sku': sku,
      };
}

/// A piece of floor work, of any kind.
class Task {
  final int? assignedTo;
  final String? assignedToName;
  final DateTime? claimedAt;
  final DateTime? createdAt;
  final int? cycleCountId;
  final DateTime? dueAt;
  /// What happened to it, oldest first (`GET /tasks/{id}` only)
  final List<TaskEvent> events;
  final DateTime? finishedAt;
  final String? fromLocation;
  final String? fromScanCode;
  final int? fromStorageId;
  /// BATCH: the tasks picked together share the lead task's id
  final int? groupId;
  /// Paused by a supervisor: not handed out
  final bool held;
  final int id;
  /// PICK, MOVE, REPLENISH, RECEIVE, PUTAWAY, COUNT or YARD_MOVE
  final String kind;
  /// Past its due time
  final bool late;
  final int? loadId;
  final String? loadReference;
  final int? lotId;
  final String? lotScanCode;
  final MoveTask? move;
  final String? note;
  final int? orderId;
  final String? orderNumber;
  final int? palletId;
  final String? palletScanCode;
  final PickTask? pick;
  final int? pickId;
  /// 1 (most urgent) to 5
  final int priority;
  /// Base units
  final int? qty;
  final int? refId;
  /// PICK_FACE (replenishment), KIT_WORK_ORDER or CROSS_DOCK (clearing a lane)
  final String? refType;
  final int? shortQty;
  final String? shortReason;
  final String? sku;
  final DateTime? startedAt;
  /// OPEN, ASSIGNED, IN_PROGRESS, DONE, SHORT or CANCELLED
  final String status;
  /// What to do, e.g. "Pick 12 x 1000-1000-01" or "Count A-01-1"
  final String title;
  final int? toDockId;
  /// The destination: a location, or for YARD_MOVE "Dock #1" or "Spot S1"
  final String? toLocation;
  /// What to scan at the destination
  final String? toScanCode;
  final int? toStorageId;
  final int? toYardSpotId;
  /// CLUSTER: the tote this pick goes into
  final String? toteScanCode;
  final String? trailerFrom;
  /// YARD_MOVE: the trailer, its destination and where it was (design.md §19.3)
  final int? trailerId;
  final String? trailerNumber;
  final int warehouseId;
  final int? waveId;
  final String? waveName;
  /// The storage region of its first location
  final String? zone;

  const Task({
    this.assignedTo,
    this.assignedToName,
    this.claimedAt,
    this.createdAt,
    this.cycleCountId,
    this.dueAt,
    required this.events,
    this.finishedAt,
    this.fromLocation,
    this.fromScanCode,
    this.fromStorageId,
    this.groupId,
    required this.held,
    required this.id,
    required this.kind,
    required this.late,
    this.loadId,
    this.loadReference,
    this.lotId,
    this.lotScanCode,
    this.move,
    this.note,
    this.orderId,
    this.orderNumber,
    this.palletId,
    this.palletScanCode,
    this.pick,
    this.pickId,
    required this.priority,
    this.qty,
    this.refId,
    this.refType,
    this.shortQty,
    this.shortReason,
    this.sku,
    this.startedAt,
    required this.status,
    required this.title,
    this.toDockId,
    this.toLocation,
    this.toScanCode,
    this.toStorageId,
    this.toYardSpotId,
    this.toteScanCode,
    this.trailerFrom,
    this.trailerId,
    this.trailerNumber,
    required this.warehouseId,
    this.waveId,
    this.waveName,
    this.zone,
  });

  factory Task.fromJson(Map<String, dynamic> json) => Task(
        assignedTo: json['assignedTo'] == null ? null : (json['assignedTo'] as num).toInt(),
        assignedToName: json['assignedToName'] == null ? null : json['assignedToName'] as String,
        claimedAt: json['claimedAt'] == null ? null : DateTime.parse(json['claimedAt'] as String),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        cycleCountId: json['cycleCountId'] == null ? null : (json['cycleCountId'] as num).toInt(),
        dueAt: json['dueAt'] == null ? null : DateTime.parse(json['dueAt'] as String),
        events: (json['events'] as List<dynamic>).map((e) => TaskEvent.fromJson(e as Map<String, dynamic>)).toList(),
        finishedAt: json['finishedAt'] == null ? null : DateTime.parse(json['finishedAt'] as String),
        fromLocation: json['fromLocation'] == null ? null : json['fromLocation'] as String,
        fromScanCode: json['fromScanCode'] == null ? null : json['fromScanCode'] as String,
        fromStorageId: json['fromStorageId'] == null ? null : (json['fromStorageId'] as num).toInt(),
        groupId: json['groupId'] == null ? null : (json['groupId'] as num).toInt(),
        held: json['held'] as bool,
        id: (json['id'] as num).toInt(),
        kind: json['kind'] as String,
        late: json['late'] as bool,
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        loadReference: json['loadReference'] == null ? null : json['loadReference'] as String,
        lotId: json['lotId'] == null ? null : (json['lotId'] as num).toInt(),
        lotScanCode: json['lotScanCode'] == null ? null : json['lotScanCode'] as String,
        move: json['move'] == null ? null : MoveTask.fromJson(json['move'] as Map<String, dynamic>),
        note: json['note'] == null ? null : json['note'] as String,
        orderId: json['orderId'] == null ? null : (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] == null ? null : json['orderNumber'] as String,
        palletId: json['palletId'] == null ? null : (json['palletId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        pick: json['pick'] == null ? null : PickTask.fromJson(json['pick'] as Map<String, dynamic>),
        pickId: json['pickId'] == null ? null : (json['pickId'] as num).toInt(),
        priority: (json['priority'] as num).toInt(),
        qty: json['qty'] == null ? null : (json['qty'] as num).toInt(),
        refId: json['refId'] == null ? null : (json['refId'] as num).toInt(),
        refType: json['refType'] == null ? null : json['refType'] as String,
        shortQty: json['shortQty'] == null ? null : (json['shortQty'] as num).toInt(),
        shortReason: json['shortReason'] == null ? null : json['shortReason'] as String,
        sku: json['sku'] == null ? null : json['sku'] as String,
        startedAt: json['startedAt'] == null ? null : DateTime.parse(json['startedAt'] as String),
        status: json['status'] as String,
        title: json['title'] as String,
        toDockId: json['toDockId'] == null ? null : (json['toDockId'] as num).toInt(),
        toLocation: json['toLocation'] == null ? null : json['toLocation'] as String,
        toScanCode: json['toScanCode'] == null ? null : json['toScanCode'] as String,
        toStorageId: json['toStorageId'] == null ? null : (json['toStorageId'] as num).toInt(),
        toYardSpotId: json['toYardSpotId'] == null ? null : (json['toYardSpotId'] as num).toInt(),
        toteScanCode: json['toteScanCode'] == null ? null : json['toteScanCode'] as String,
        trailerFrom: json['trailerFrom'] == null ? null : json['trailerFrom'] as String,
        trailerId: json['trailerId'] == null ? null : (json['trailerId'] as num).toInt(),
        trailerNumber: json['trailerNumber'] == null ? null : json['trailerNumber'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
        waveId: json['waveId'] == null ? null : (json['waveId'] as num).toInt(),
        waveName: json['waveName'] == null ? null : json['waveName'] as String,
        zone: json['zone'] == null ? null : json['zone'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (assignedTo != null) 'assignedTo': assignedTo,
        if (assignedToName != null) 'assignedToName': assignedToName,
        if (claimedAt != null) 'claimedAt': claimedAt?.toUtc().toIso8601String(),
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (cycleCountId != null) 'cycleCountId': cycleCountId,
        if (dueAt != null) 'dueAt': dueAt?.toUtc().toIso8601String(),
        'events': events.map((e) => e.toJson()).toList(),
        if (finishedAt != null) 'finishedAt': finishedAt?.toUtc().toIso8601String(),
        if (fromLocation != null) 'fromLocation': fromLocation,
        if (fromScanCode != null) 'fromScanCode': fromScanCode,
        if (fromStorageId != null) 'fromStorageId': fromStorageId,
        if (groupId != null) 'groupId': groupId,
        'held': held,
        'id': id,
        'kind': kind,
        'late': late,
        if (loadId != null) 'loadId': loadId,
        if (loadReference != null) 'loadReference': loadReference,
        if (lotId != null) 'lotId': lotId,
        if (lotScanCode != null) 'lotScanCode': lotScanCode,
        if (move != null) 'move': move?.toJson(),
        if (note != null) 'note': note,
        if (orderId != null) 'orderId': orderId,
        if (orderNumber != null) 'orderNumber': orderNumber,
        if (palletId != null) 'palletId': palletId,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        if (pick != null) 'pick': pick?.toJson(),
        if (pickId != null) 'pickId': pickId,
        'priority': priority,
        if (qty != null) 'qty': qty,
        if (refId != null) 'refId': refId,
        if (refType != null) 'refType': refType,
        if (shortQty != null) 'shortQty': shortQty,
        if (shortReason != null) 'shortReason': shortReason,
        if (sku != null) 'sku': sku,
        if (startedAt != null) 'startedAt': startedAt?.toUtc().toIso8601String(),
        'status': status,
        'title': title,
        if (toDockId != null) 'toDockId': toDockId,
        if (toLocation != null) 'toLocation': toLocation,
        if (toScanCode != null) 'toScanCode': toScanCode,
        if (toStorageId != null) 'toStorageId': toStorageId,
        if (toYardSpotId != null) 'toYardSpotId': toYardSpotId,
        if (toteScanCode != null) 'toteScanCode': toteScanCode,
        if (trailerFrom != null) 'trailerFrom': trailerFrom,
        if (trailerId != null) 'trailerId': trailerId,
        if (trailerNumber != null) 'trailerNumber': trailerNumber,
        'warehouseId': warehouseId,
        if (waveId != null) 'waveId': waveId,
        if (waveName != null) 'waveName': waveName,
        if (zone != null) 'zone': zone,
      };
}

/// Something that happened to a task.
class TaskEvent {
  final DateTime at;
  final String? detail;
  /// CREATED, CLAIMED, STARTED, SKIPPED, PAUSED, RESUMED, REASSIGNED, REPRIORITIZED, HELD, RELEASED, DONE, SHORT or CANCELLED
  final String event;
  final int? userId;
  final String? userName;

  const TaskEvent({
    required this.at,
    this.detail,
    required this.event,
    this.userId,
    this.userName,
  });

  factory TaskEvent.fromJson(Map<String, dynamic> json) => TaskEvent(
        at: DateTime.parse(json['at'] as String),
        detail: json['detail'] == null ? null : json['detail'] as String,
        event: json['event'] as String,
        userId: json['userId'] == null ? null : (json['userId'] as num).toInt(),
        userName: json['userName'] == null ? null : json['userName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'at': at.toUtc().toIso8601String(),
        if (detail != null) 'detail': detail,
        'event': event,
        if (userId != null) 'userId': userId,
        if (userName != null) 'userName': userName,
      };
}

/// Open floor work by kind (design.md §21.1).
class TaskKindKpis {
  final int inProgress;
  final String kind;
  /// Live and past their due time
  final int late;
  /// Minutes the oldest waiting task has waited
  final int? oldestMinutes;
  /// Waiting in the queue or for the worker it is assigned to
  final int waiting;

  const TaskKindKpis({
    required this.inProgress,
    required this.kind,
    required this.late,
    this.oldestMinutes,
    required this.waiting,
  });

  factory TaskKindKpis.fromJson(Map<String, dynamic> json) => TaskKindKpis(
        inProgress: (json['inProgress'] as num).toInt(),
        kind: json['kind'] as String,
        late: (json['late'] as num).toInt(),
        oldestMinutes: json['oldestMinutes'] == null ? null : (json['oldestMinutes'] as num).toInt(),
        waiting: (json['waiting'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'inProgress': inProgress,
        'kind': kind,
        'late': late,
        if (oldestMinutes != null) 'oldestMinutes': oldestMinutes,
        'waiting': waiting,
      };
}

class TaskPriorityDto {
  /// 1 (most urgent) to 5
  final int priority;

  const TaskPriorityDto({
    required this.priority,
  });

  factory TaskPriorityDto.fromJson(Map<String, dynamic> json) => TaskPriorityDto(
        priority: (json['priority'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'priority': priority,
      };
}

/// A tenant as the platform console shows it: counts, not data.
class TenantInfo {
  final String code;
  final DateTime? createdAt;
  final int? databaseBytes;
  /// Without any password
  final String databaseUrl;
  /// The latest sign-in or token refresh
  final DateTime? lastActivity;
  final String name;
  /// ACTIVE or SUSPENDED
  final String status;
  /// Active users
  final int? users;

  const TenantInfo({
    required this.code,
    this.createdAt,
    this.databaseBytes,
    required this.databaseUrl,
    this.lastActivity,
    required this.name,
    required this.status,
    this.users,
  });

  factory TenantInfo.fromJson(Map<String, dynamic> json) => TenantInfo(
        code: json['code'] as String,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        databaseBytes: json['databaseBytes'] == null ? null : (json['databaseBytes'] as num).toInt(),
        databaseUrl: json['databaseUrl'] as String,
        lastActivity: json['lastActivity'] == null ? null : DateTime.parse(json['lastActivity'] as String),
        name: json['name'] as String,
        status: json['status'] as String,
        users: json['users'] == null ? null : (json['users'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'code': code,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (databaseBytes != null) 'databaseBytes': databaseBytes,
        'databaseUrl': databaseUrl,
        if (lastActivity != null) 'lastActivity': lastActivity?.toUtc().toIso8601String(),
        'name': name,
        'status': status,
        if (users != null) 'users': users,
      };
}

class TimesheetDayDto {
  final String date;
  final int normalTimeWorked;
  final int overtimeWorked;
  final List<PunchTimeDto> punchTimes;
  final double totalTimeHours;

  const TimesheetDayDto({
    required this.date,
    required this.normalTimeWorked,
    required this.overtimeWorked,
    required this.punchTimes,
    required this.totalTimeHours,
  });

  factory TimesheetDayDto.fromJson(Map<String, dynamic> json) => TimesheetDayDto(
        date: json['date'] as String,
        normalTimeWorked: (json['normalTimeWorked'] as num).toInt(),
        overtimeWorked: (json['overtimeWorked'] as num).toInt(),
        punchTimes: (json['punchTimes'] as List<dynamic>).map((e) => PunchTimeDto.fromJson(e as Map<String, dynamic>)).toList(),
        totalTimeHours: (json['totalTimeHours'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'date': date,
        'normalTimeWorked': normalTimeWorked,
        'overtimeWorked': overtimeWorked,
        'punchTimes': punchTimes.map((e) => e.toJson()).toList(),
        'totalTimeHours': totalTimeHours,
      };
}

class TimesheetDto {
  final List<TimesheetDayDto> days;
  final String fullName;
  final int normalTimeWorked;
  final int overtimeWorked;
  final double totalTimeHours;
  final int userId;
  final String username;

  const TimesheetDto({
    required this.days,
    required this.fullName,
    required this.normalTimeWorked,
    required this.overtimeWorked,
    required this.totalTimeHours,
    required this.userId,
    required this.username,
  });

  factory TimesheetDto.fromJson(Map<String, dynamic> json) => TimesheetDto(
        days: (json['days'] as List<dynamic>).map((e) => TimesheetDayDto.fromJson(e as Map<String, dynamic>)).toList(),
        fullName: json['fullName'] as String,
        normalTimeWorked: (json['normalTimeWorked'] as num).toInt(),
        overtimeWorked: (json['overtimeWorked'] as num).toInt(),
        totalTimeHours: (json['totalTimeHours'] as num).toDouble(),
        userId: (json['userId'] as num).toInt(),
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        'days': days.map((e) => e.toJson()).toList(),
        'fullName': fullName,
        'normalTimeWorked': normalTimeWorked,
        'overtimeWorked': overtimeWorked,
        'totalTimeHours': totalTimeHours,
        'userId': userId,
        'username': username,
      };
}

/// The totals of a receipt.
class Totals {
  /// A line is outside tolerance or damaged, or something unexpected arrived
  final bool discrepancy;
  final int lines;
  final int linesAsExpected;
  final int unitsDamaged;
  final int unitsExpected;
  final int unitsExtra;
  final int unitsOver;
  final int unitsReceived;
  final int unitsShort;

  const Totals({
    required this.discrepancy,
    required this.lines,
    required this.linesAsExpected,
    required this.unitsDamaged,
    required this.unitsExpected,
    required this.unitsExtra,
    required this.unitsOver,
    required this.unitsReceived,
    required this.unitsShort,
  });

  factory Totals.fromJson(Map<String, dynamic> json) => Totals(
        discrepancy: json['discrepancy'] as bool,
        lines: (json['lines'] as num).toInt(),
        linesAsExpected: (json['linesAsExpected'] as num).toInt(),
        unitsDamaged: (json['unitsDamaged'] as num).toInt(),
        unitsExpected: (json['unitsExpected'] as num).toInt(),
        unitsExtra: (json['unitsExtra'] as num).toInt(),
        unitsOver: (json['unitsOver'] as num).toInt(),
        unitsReceived: (json['unitsReceived'] as num).toInt(),
        unitsShort: (json['unitsShort'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'discrepancy': discrepancy,
        'lines': lines,
        'linesAsExpected': linesAsExpected,
        'unitsDamaged': unitsDamaged,
        'unitsExpected': unitsExpected,
        'unitsExtra': unitsExtra,
        'unitsOver': unitsOver,
        'unitsReceived': unitsReceived,
        'unitsShort': unitsShort,
      };
}

class Trace {
  final List<TraceHandled> handled;
  final List<TraceLot> inTransit;
  /// Kit lots on hand built from recalled lots (shipped kits are under shipped)
  final List<TraceLot> kits;
  final List<TraceLot> onHand;
  final Progress progress;
  final List<TraceShipment> shipped;

  const Trace({
    required this.handled,
    required this.inTransit,
    required this.kits,
    required this.onHand,
    required this.progress,
    required this.shipped,
  });

  factory Trace.fromJson(Map<String, dynamic> json) => Trace(
        handled: (json['handled'] as List<dynamic>).map((e) => TraceHandled.fromJson(e as Map<String, dynamic>)).toList(),
        inTransit: (json['inTransit'] as List<dynamic>).map((e) => TraceLot.fromJson(e as Map<String, dynamic>)).toList(),
        kits: (json['kits'] as List<dynamic>).map((e) => TraceLot.fromJson(e as Map<String, dynamic>)).toList(),
        onHand: (json['onHand'] as List<dynamic>).map((e) => TraceLot.fromJson(e as Map<String, dynamic>)).toList(),
        progress: Progress.fromJson(json['progress'] as Map<String, dynamic>),
        shipped: (json['shipped'] as List<dynamic>).map((e) => TraceShipment.fromJson(e as Map<String, dynamic>)).toList(),
      );

  Map<String, dynamic> toJson() => {
        'handled': handled.map((e) => e.toJson()).toList(),
        'inTransit': inTransit.map((e) => e.toJson()).toList(),
        'kits': kits.map((e) => e.toJson()).toList(),
        'onHand': onHand.map((e) => e.toJson()).toList(),
        'progress': progress.toJson(),
        'shipped': shipped.map((e) => e.toJson()).toList(),
      };
}

class TraceHandled {
  final DateTime? at;
  /// RETURNED, SENT_TO_VENDOR or DISPOSED
  final String kind;
  final String? lotCode;
  final int lotId;
  final int qty;
  /// The RMA, vendor return or adjustment
  final String? reference;

  const TraceHandled({
    this.at,
    required this.kind,
    this.lotCode,
    required this.lotId,
    required this.qty,
    this.reference,
  });

  factory TraceHandled.fromJson(Map<String, dynamic> json) => TraceHandled(
        at: json['at'] == null ? null : DateTime.parse(json['at'] as String),
        kind: json['kind'] as String,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        reference: json['reference'] == null ? null : json['reference'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (at != null) 'at': at?.toUtc().toIso8601String(),
        'kind': kind,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        'qty': qty,
        if (reference != null) 'reference': reference,
      };
}

class TraceLot {
  final DateTime? bestBy;
  /// Under a hold of this recall
  final bool held;
  /// A kit built from a recalled lot
  final bool kit;
  final String? lotCode;
  final int lotId;
  final String? palletScanCode;
  final int qty;
  final String sku;
  final String status;
  final String? storageName;
  /// In transit: the transfer or load
  final int? transferId;
  final double? value;
  final String? warehouse;
  final int? warehouseId;

  const TraceLot({
    this.bestBy,
    required this.held,
    required this.kit,
    this.lotCode,
    required this.lotId,
    this.palletScanCode,
    required this.qty,
    required this.sku,
    required this.status,
    this.storageName,
    this.transferId,
    this.value,
    this.warehouse,
    this.warehouseId,
  });

  factory TraceLot.fromJson(Map<String, dynamic> json) => TraceLot(
        bestBy: json['bestBy'] == null ? null : DateTime.parse(json['bestBy'] as String),
        held: json['held'] as bool,
        kit: json['kit'] as bool,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        palletScanCode: json['palletScanCode'] == null ? null : json['palletScanCode'] as String,
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
        status: json['status'] as String,
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
        transferId: json['transferId'] == null ? null : (json['transferId'] as num).toInt(),
        value: json['value'] == null ? null : (json['value'] as num).toDouble(),
        warehouse: json['warehouse'] == null ? null : json['warehouse'] as String,
        warehouseId: json['warehouseId'] == null ? null : (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (bestBy != null) 'bestBy': bestBy?.toUtc().toIso8601String(),
        'held': held,
        'kit': kit,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        if (palletScanCode != null) 'palletScanCode': palletScanCode,
        'qty': qty,
        'sku': sku,
        'status': status,
        if (storageName != null) 'storageName': storageName,
        if (transferId != null) 'transferId': transferId,
        if (value != null) 'value': value,
        if (warehouse != null) 'warehouse': warehouse,
        if (warehouseId != null) 'warehouseId': warehouseId,
      };
}

class TraceShipment {
  final int? customerId;
  final String? customerName;
  final bool kit;
  final int loadId;
  final String? lotCode;
  final int lotId;
  final int? orderId;
  final int? orderLineId;
  final String? orderNumber;
  final int qty;
  final List<String> serials;
  final DateTime? shipDate;
  final String sku;

  const TraceShipment({
    this.customerId,
    this.customerName,
    required this.kit,
    required this.loadId,
    this.lotCode,
    required this.lotId,
    this.orderId,
    this.orderLineId,
    this.orderNumber,
    required this.qty,
    required this.serials,
    this.shipDate,
    required this.sku,
  });

  factory TraceShipment.fromJson(Map<String, dynamic> json) => TraceShipment(
        customerId: json['customerId'] == null ? null : (json['customerId'] as num).toInt(),
        customerName: json['customerName'] == null ? null : json['customerName'] as String,
        kit: json['kit'] as bool,
        loadId: (json['loadId'] as num).toInt(),
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        orderId: json['orderId'] == null ? null : (json['orderId'] as num).toInt(),
        orderLineId: json['orderLineId'] == null ? null : (json['orderLineId'] as num).toInt(),
        orderNumber: json['orderNumber'] == null ? null : json['orderNumber'] as String,
        qty: (json['qty'] as num).toInt(),
        serials: (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        shipDate: json['shipDate'] == null ? null : DateTime.parse(json['shipDate'] as String),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (customerId != null) 'customerId': customerId,
        if (customerName != null) 'customerName': customerName,
        'kit': kit,
        'loadId': loadId,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        if (orderId != null) 'orderId': orderId,
        if (orderLineId != null) 'orderLineId': orderLineId,
        if (orderNumber != null) 'orderNumber': orderNumber,
        'qty': qty,
        'serials': serials,
        if (shipDate != null) 'shipDate': shipDate?.toUtc().toIso8601String(),
        'sku': sku,
      };
}

/// Changes what is known about a trailer.
class TrailerDto {
  final String? note;
  final String? sealNumber;
  /// EMPTY, LOADED or PARTIAL
  final String? state;

  const TrailerDto({
    this.note,
    this.sealNumber,
    this.state,
  });

  factory TrailerDto.fromJson(Map<String, dynamic> json) => TrailerDto(
        note: json['note'] == null ? null : json['note'] as String,
        sealNumber: json['sealNumber'] == null ? null : json['sealNumber'] as String,
        state: json['state'] == null ? null : json['state'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (note != null) 'note': note,
        if (sealNumber != null) 'sealNumber': sealNumber,
        if (state != null) 'state': state,
      };
}

/// A load on a trailer.
class TrailerLoad {
  final int id;
  /// RECEIVING, SHIPPING or TRANSFER
  final String loadType;
  final String? referenceNumber;
  final String status;

  const TrailerLoad({
    required this.id,
    required this.loadType,
    this.referenceNumber,
    required this.status,
  });

  factory TrailerLoad.fromJson(Map<String, dynamic> json) => TrailerLoad(
        id: (json['id'] as num).toInt(),
        loadType: json['loadType'] as String,
        referenceNumber: json['referenceNumber'] == null ? null : json['referenceNumber'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        'loadType': loadType,
        if (referenceNumber != null) 'referenceNumber': referenceNumber,
        'status': status,
      };
}

/// A transfer between warehouses.
class Transfer {
  final String? carrier;
  final DateTime? createdAt;
  final DateTime? expectedDate;
  final int fromWarehouseId;
  final String? fromWarehouseName;
  final int id;
  final List<TransferLine> lines;
  final String? note;
  /// Past its expected date and not yet received
  final bool overdue;
  final DateTime? receivedAt;
  /// The load it is received from in the other warehouse
  final int? receivingLoadId;
  final DateTime? shipDate;
  final DateTime? shippedAt;
  /// The load it is picked onto in the sending warehouse
  final int? shippingLoadId;
  /// DRAFT, PICKING, IN_TRANSIT, RECEIVED or CANCELLED
  final String status;
  final int toWarehouseId;
  final String? toWarehouseName;

  const Transfer({
    this.carrier,
    this.createdAt,
    this.expectedDate,
    required this.fromWarehouseId,
    this.fromWarehouseName,
    required this.id,
    required this.lines,
    this.note,
    required this.overdue,
    this.receivedAt,
    this.receivingLoadId,
    this.shipDate,
    this.shippedAt,
    this.shippingLoadId,
    required this.status,
    required this.toWarehouseId,
    this.toWarehouseName,
  });

  factory Transfer.fromJson(Map<String, dynamic> json) => Transfer(
        carrier: json['carrier'] == null ? null : json['carrier'] as String,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        expectedDate: json['expectedDate'] == null ? null : DateTime.parse(json['expectedDate'] as String),
        fromWarehouseId: (json['fromWarehouseId'] as num).toInt(),
        fromWarehouseName: json['fromWarehouseName'] == null ? null : json['fromWarehouseName'] as String,
        id: (json['id'] as num).toInt(),
        lines: (json['lines'] as List<dynamic>).map((e) => TransferLine.fromJson(e as Map<String, dynamic>)).toList(),
        note: json['note'] == null ? null : json['note'] as String,
        overdue: json['overdue'] as bool,
        receivedAt: json['receivedAt'] == null ? null : DateTime.parse(json['receivedAt'] as String),
        receivingLoadId: json['receivingLoadId'] == null ? null : (json['receivingLoadId'] as num).toInt(),
        shipDate: json['shipDate'] == null ? null : DateTime.parse(json['shipDate'] as String),
        shippedAt: json['shippedAt'] == null ? null : DateTime.parse(json['shippedAt'] as String),
        shippingLoadId: json['shippingLoadId'] == null ? null : (json['shippingLoadId'] as num).toInt(),
        status: json['status'] as String,
        toWarehouseId: (json['toWarehouseId'] as num).toInt(),
        toWarehouseName: json['toWarehouseName'] == null ? null : json['toWarehouseName'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (carrier != null) 'carrier': carrier,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (expectedDate != null) 'expectedDate': expectedDate?.toUtc().toIso8601String(),
        'fromWarehouseId': fromWarehouseId,
        if (fromWarehouseName != null) 'fromWarehouseName': fromWarehouseName,
        'id': id,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (note != null) 'note': note,
        'overdue': overdue,
        if (receivedAt != null) 'receivedAt': receivedAt?.toUtc().toIso8601String(),
        if (receivingLoadId != null) 'receivingLoadId': receivingLoadId,
        if (shipDate != null) 'shipDate': shipDate?.toUtc().toIso8601String(),
        if (shippedAt != null) 'shippedAt': shippedAt?.toUtc().toIso8601String(),
        if (shippingLoadId != null) 'shippingLoadId': shippingLoadId,
        'status': status,
        'toWarehouseId': toWarehouseId,
        if (toWarehouseName != null) 'toWarehouseName': toWarehouseName,
      };
}

/// The result of a status change.
class TransferChange {
  /// What couldn't be allocated, when picking starts
  final List<Shortage> shortages;
  final Transfer transfer;

  const TransferChange({
    required this.shortages,
    required this.transfer,
  });

  factory TransferChange.fromJson(Map<String, dynamic> json) => TransferChange(
        shortages: (json['shortages'] as List<dynamic>).map((e) => Shortage.fromJson(e as Map<String, dynamic>)).toList(),
        transfer: Transfer.fromJson(json['transfer'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'shortages': shortages.map((e) => e.toJson()).toList(),
        'transfer': transfer.toJson(),
      };
}

/// A new transfer (`POST /transfers`).
class TransferDto {
  final String? carrier;
  final DateTime? expectedDate;
  final int fromWarehouseId;
  final List<TransferLineDto> lines;
  final String? note;
  final DateTime? shipDate;
  final int toWarehouseId;

  const TransferDto({
    this.carrier,
    this.expectedDate,
    required this.fromWarehouseId,
    required this.lines,
    this.note,
    this.shipDate,
    required this.toWarehouseId,
  });

  factory TransferDto.fromJson(Map<String, dynamic> json) => TransferDto(
        carrier: json['carrier'] == null ? null : json['carrier'] as String,
        expectedDate: json['expectedDate'] == null ? null : DateTime.parse(json['expectedDate'] as String),
        fromWarehouseId: (json['fromWarehouseId'] as num).toInt(),
        lines: (json['lines'] as List<dynamic>).map((e) => TransferLineDto.fromJson(e as Map<String, dynamic>)).toList(),
        note: json['note'] == null ? null : json['note'] as String,
        shipDate: json['shipDate'] == null ? null : DateTime.parse(json['shipDate'] as String),
        toWarehouseId: (json['toWarehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrier != null) 'carrier': carrier,
        if (expectedDate != null) 'expectedDate': expectedDate?.toUtc().toIso8601String(),
        'fromWarehouseId': fromWarehouseId,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (note != null) 'note': note,
        if (shipDate != null) 'shipDate': shipDate?.toUtc().toIso8601String(),
        'toWarehouseId': toWarehouseId,
      };
}

class TransferLine {
  /// Allocated on the shipping load
  final int allocated;
  final int id;
  final String? name;
  /// Picked onto the shipping load
  final int picked;
  /// Base units asked for
  final int qty;
  final String sku;

  const TransferLine({
    required this.allocated,
    required this.id,
    this.name,
    required this.picked,
    required this.qty,
    required this.sku,
  });

  factory TransferLine.fromJson(Map<String, dynamic> json) => TransferLine(
        allocated: (json['allocated'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        name: json['name'] == null ? null : json['name'] as String,
        picked: (json['picked'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'allocated': allocated,
        'id': id,
        if (name != null) 'name': name,
        'picked': picked,
        'qty': qty,
        'sku': sku,
      };
}

/// A line of a new transfer.
class TransferLineDto {
  final int qty;
  final String sku;
  /// The unit `qty` is in (the base unit when left out)
  final String? uom;

  const TransferLineDto({
    required this.qty,
    required this.sku,
    this.uom,
  });

  factory TransferLineDto.fromJson(Map<String, dynamic> json) => TransferLineDto(
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
        uom: json['uom'] == null ? null : json['uom'] as String,
      );

  Map<String, dynamic> toJson() => {
        'qty': qty,
        'sku': sku,
        if (uom != null) 'uom': uom,
      };
}

/// A status change (`PUT /transfers/{id}/status`): PICKING, IN_TRANSIT or CANCELLED.
class TransferStatusDto {
  final String status;

  const TransferStatusDto({
    required this.status,
  });

  factory TransferStatusDto.fromJson(Map<String, dynamic> json) => TransferStatusDto(
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        'status': status,
      };
}

/// A load still to book.
class UnbookedLoad {
  final int? carrierCompanyId;
  final String? carrierName;
  final int? dockId;
  final String? dockName;
  final DateTime expectedDelivery;
  final int id;
  final int? numberOfPallets;
  final String referenceNumber;
  final String status;
  final String type;

  const UnbookedLoad({
    this.carrierCompanyId,
    this.carrierName,
    this.dockId,
    this.dockName,
    required this.expectedDelivery,
    required this.id,
    this.numberOfPallets,
    required this.referenceNumber,
    required this.status,
    required this.type,
  });

  factory UnbookedLoad.fromJson(Map<String, dynamic> json) => UnbookedLoad(
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        expectedDelivery: DateTime.parse(json['expectedDelivery'] as String),
        id: (json['id'] as num).toInt(),
        numberOfPallets: json['numberOfPallets'] == null ? null : (json['numberOfPallets'] as num).toInt(),
        referenceNumber: json['referenceNumber'] as String,
        status: json['status'] as String,
        type: json['type'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (carrierName != null) 'carrierName': carrierName,
        if (dockId != null) 'dockId': dockId,
        if (dockName != null) 'dockName': dockName,
        'expectedDelivery': expectedDelivery.toUtc().toIso8601String(),
        'id': id,
        if (numberOfPallets != null) 'numberOfPallets': numberOfPallets,
        'referenceNumber': referenceNumber,
        'status': status,
        'type': type,
      };
}

/// Where a picked pick's stock goes back (KI-67).
class UnpickDto {
  /// The storage location it goes back to
  final String toStorageScanCode;

  const UnpickDto({
    required this.toStorageScanCode,
  });

  factory UnpickDto.fromJson(Map<String, dynamic> json) => UnpickDto(
        toStorageScanCode: json['toStorageScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'toStorageScanCode': toStorageScanCode,
      };
}

class UpcomingLoad {
  final String? dockName;
  final DateTime expectedDelivery;
  final int id;
  final String loadType;
  final String? referenceNumber;
  final String status;

  const UpcomingLoad({
    this.dockName,
    required this.expectedDelivery,
    required this.id,
    required this.loadType,
    this.referenceNumber,
    required this.status,
  });

  factory UpcomingLoad.fromJson(Map<String, dynamic> json) => UpcomingLoad(
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        expectedDelivery: DateTime.parse(json['expectedDelivery'] as String),
        id: (json['id'] as num).toInt(),
        loadType: json['loadType'] as String,
        referenceNumber: json['referenceNumber'] == null ? null : json['referenceNumber'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (dockName != null) 'dockName': dockName,
        'expectedDelivery': expectedDelivery.toUtc().toIso8601String(),
        'id': id,
        'loadType': loadType,
        if (referenceNumber != null) 'referenceNumber': referenceNumber,
        'status': status,
      };
}

class User {
  /// METADATA: Active flag
  final bool? active;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  final String emailAddress;
  final String? firstName;
  final int id;
  final String? lastName;
  final String? password;
  final String role;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  final String username;

  const User({
    this.active,
    this.createdAt,
    this.createdBy,
    required this.emailAddress,
    this.firstName,
    required this.id,
    this.lastName,
    this.password,
    required this.role,
    this.updatedAt,
    this.updatedBy,
    required this.username,
  });

  factory User.fromJson(Map<String, dynamic> json) => User(
        active: json['active'] == null ? null : json['active'] as bool,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        emailAddress: json['emailAddress'] as String,
        firstName: json['firstName'] == null ? null : json['firstName'] as String,
        id: (json['id'] as num).toInt(),
        lastName: json['lastName'] == null ? null : json['lastName'] as String,
        password: json['password'] == null ? null : json['password'] as String,
        role: json['role'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'emailAddress': emailAddress,
        if (firstName != null) 'firstName': firstName,
        'id': id,
        if (lastName != null) 'lastName': lastName,
        if (password != null) 'password': password,
        'role': role,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'username': username,
      };
}

/// A user as the Users page shows them, with when they last logged in and whether they are
/// locked out after too many failed logins.
class UserAccount {
  final bool active;
  final DateTime? createdAt;
  final String emailAddress;
  final String? firstName;
  final int id;
  final DateTime? lastLoginAt;
  final String? lastName;
  final bool locked;
  final String role;
  final String username;

  const UserAccount({
    required this.active,
    this.createdAt,
    required this.emailAddress,
    this.firstName,
    required this.id,
    this.lastLoginAt,
    this.lastName,
    required this.locked,
    required this.role,
    required this.username,
  });

  factory UserAccount.fromJson(Map<String, dynamic> json) => UserAccount(
        active: json['active'] as bool,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        emailAddress: json['emailAddress'] as String,
        firstName: json['firstName'] == null ? null : json['firstName'] as String,
        id: (json['id'] as num).toInt(),
        lastLoginAt: json['lastLoginAt'] == null ? null : DateTime.parse(json['lastLoginAt'] as String),
        lastName: json['lastName'] == null ? null : json['lastName'] as String,
        locked: json['locked'] as bool,
        role: json['role'] as String,
        username: json['username'] as String,
      );

  Map<String, dynamic> toJson() => {
        'active': active,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        'emailAddress': emailAddress,
        if (firstName != null) 'firstName': firstName,
        'id': id,
        if (lastLoginAt != null) 'lastLoginAt': lastLoginAt?.toUtc().toIso8601String(),
        if (lastName != null) 'lastName': lastName,
        'locked': locked,
        'role': role,
        'username': username,
      };
}

/// Disable or enable a user (`PUT /api/users/{id}/active`).
class UserActiveDto {
  final bool active;

  const UserActiveDto({
    required this.active,
  });

  factory UserActiveDto.fromJson(Map<String, dynamic> json) => UserActiveDto(
        active: json['active'] as bool,
      );

  Map<String, dynamic> toJson() => {
        'active': active,
      };
}

/// A user's name and email (`PUT /api/users/{id}`).
class UserDetailsDto {
  final String emailAddress;
  final String firstName;
  final String lastName;

  const UserDetailsDto({
    required this.emailAddress,
    required this.firstName,
    required this.lastName,
  });

  factory UserDetailsDto.fromJson(Map<String, dynamic> json) => UserDetailsDto(
        emailAddress: json['emailAddress'] as String,
        firstName: json['firstName'] as String,
        lastName: json['lastName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'emailAddress': emailAddress,
        'firstName': firstName,
        'lastName': lastName,
      };
}

/// Utilization now.
class Utilization {
  /// `space_alert_pct`
  final int alertPct;
  final String groupBy;
  final List<SpaceGroup> groups;
  /// Each location, for the floor map; only with groupBy=location
  final List<LocationSpace> locations;
  final SpaceGroup total;
  final int warehouseId;

  const Utilization({
    required this.alertPct,
    required this.groupBy,
    required this.groups,
    required this.locations,
    required this.total,
    required this.warehouseId,
  });

  factory Utilization.fromJson(Map<String, dynamic> json) => Utilization(
        alertPct: (json['alertPct'] as num).toInt(),
        groupBy: json['groupBy'] as String,
        groups: (json['groups'] as List<dynamic>).map((e) => SpaceGroup.fromJson(e as Map<String, dynamic>)).toList(),
        locations: (json['locations'] as List<dynamic>).map((e) => LocationSpace.fromJson(e as Map<String, dynamic>)).toList(),
        total: SpaceGroup.fromJson(json['total'] as Map<String, dynamic>),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'alertPct': alertPct,
        'groupBy': groupBy,
        'groups': groups.map((e) => e.toJson()).toList(),
        'locations': locations.map((e) => e.toJson()).toList(),
        'total': total.toJson(),
        'warehouseId': warehouseId,
      };
}

class Valuation {
  /// Items with stock but no unit cost (left out of the total value)
  final int itemsWithoutCost;
  final List<ValuationRow> rows;
  final int totalQty;
  final double totalValue;

  const Valuation({
    required this.itemsWithoutCost,
    required this.rows,
    required this.totalQty,
    required this.totalValue,
  });

  factory Valuation.fromJson(Map<String, dynamic> json) => Valuation(
        itemsWithoutCost: (json['itemsWithoutCost'] as num).toInt(),
        rows: (json['rows'] as List<dynamic>).map((e) => ValuationRow.fromJson(e as Map<String, dynamic>)).toList(),
        totalQty: (json['totalQty'] as num).toInt(),
        totalValue: (json['totalValue'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'itemsWithoutCost': itemsWithoutCost,
        'rows': rows.map((e) => e.toJson()).toList(),
        'totalQty': totalQty,
        'totalValue': totalValue,
      };
}

/// One item's (or, by lot, one lot's) on-hand stock (received, stored or picked) in a
/// warehouse, and its value under the warehouse's costing method (design.md §16.10).
class ValuationRow {
  /// By lot only
  final int? lotId;
  /// STANDARD, FIFO or AVERAGE
  final String method;
  final String name;
  final int qty;
  final String sku;
  /// Value ÷ quantity; `None` when some of the stock has no cost
  final double? unitCost;
  final double? value;
  final String warehouse;
  final int warehouseId;

  const ValuationRow({
    this.lotId,
    required this.method,
    required this.name,
    required this.qty,
    required this.sku,
    this.unitCost,
    this.value,
    required this.warehouse,
    required this.warehouseId,
  });

  factory ValuationRow.fromJson(Map<String, dynamic> json) => ValuationRow(
        lotId: json['lotId'] == null ? null : (json['lotId'] as num).toInt(),
        method: json['method'] as String,
        name: json['name'] as String,
        qty: (json['qty'] as num).toInt(),
        sku: json['sku'] as String,
        unitCost: json['unitCost'] == null ? null : (json['unitCost'] as num).toDouble(),
        value: json['value'] == null ? null : (json['value'] as num).toDouble(),
        warehouse: json['warehouse'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (lotId != null) 'lotId': lotId,
        'method': method,
        'name': name,
        'qty': qty,
        'sku': sku,
        if (unitCost != null) 'unitCost': unitCost,
        if (value != null) 'value': value,
        'warehouse': warehouse,
        'warehouseId': warehouseId,
      };
}

/// A page of velocity rows.
class VelocityPage {
  final int page;
  final int pageSize;
  final List<VelocityRow> rows;
  final int total;

  const VelocityPage({
    required this.page,
    required this.pageSize,
    required this.rows,
    required this.total,
  });

  factory VelocityPage.fromJson(Map<String, dynamic> json) => VelocityPage(
        page: (json['page'] as num).toInt(),
        pageSize: (json['pageSize'] as num).toInt(),
        rows: (json['rows'] as List<dynamic>).map((e) => VelocityRow.fromJson(e as Map<String, dynamic>)).toList(),
        total: (json['total'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'page': page,
        'pageSize': pageSize,
        'rows': rows.map((e) => e.toJson()).toList(),
        'total': total,
      };
}

/// A SKU's velocity and class.
class VelocityRow {
  /// A, B, C or N (no picks in the window)
  final String abcClass;
  final double avgDailyUnits;
  final String basis;
  final bool classLocked;
  final String computedAt;
  /// The class the numbers give (differs when locked)
  final String computedClass;
  final String? itemName;
  final int orders;
  final int pickLines;
  final int rank;
  /// The share (%) of the basis taken by the SKUs ranked above it
  final double shareBefore;
  final String sku;
  final int units;
  /// Only with VIEW_FINANCIALS
  final double? value;
  final int warehouseId;
  final int windowDays;

  const VelocityRow({
    required this.abcClass,
    required this.avgDailyUnits,
    required this.basis,
    required this.classLocked,
    required this.computedAt,
    required this.computedClass,
    this.itemName,
    required this.orders,
    required this.pickLines,
    required this.rank,
    required this.shareBefore,
    required this.sku,
    required this.units,
    this.value,
    required this.warehouseId,
    required this.windowDays,
  });

  factory VelocityRow.fromJson(Map<String, dynamic> json) => VelocityRow(
        abcClass: json['abcClass'] as String,
        avgDailyUnits: (json['avgDailyUnits'] as num).toDouble(),
        basis: json['basis'] as String,
        classLocked: json['classLocked'] as bool,
        computedAt: json['computedAt'] as String,
        computedClass: json['computedClass'] as String,
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        orders: (json['orders'] as num).toInt(),
        pickLines: (json['pickLines'] as num).toInt(),
        rank: (json['rank'] as num).toInt(),
        shareBefore: (json['shareBefore'] as num).toDouble(),
        sku: json['sku'] as String,
        units: (json['units'] as num).toInt(),
        value: json['value'] == null ? null : (json['value'] as num).toDouble(),
        warehouseId: (json['warehouseId'] as num).toInt(),
        windowDays: (json['windowDays'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'abcClass': abcClass,
        'avgDailyUnits': avgDailyUnits,
        'basis': basis,
        'classLocked': classLocked,
        'computedAt': computedAt,
        'computedClass': computedClass,
        if (itemName != null) 'itemName': itemName,
        'orders': orders,
        'pickLines': pickLines,
        'rank': rank,
        'shareBefore': shareBefore,
        'sku': sku,
        'units': units,
        if (value != null) 'value': value,
        'warehouseId': warehouseId,
        'windowDays': windowDays,
      };
}

/// What a run did.
class VelocityRun {
  final int a;
  final int b;
  final String basis;
  final int c;
  /// SKUs whose class changed
  final int changed;
  final String computedAt;
  final int n;
  final int skus;
  final int warehouseId;
  final int windowDays;

  const VelocityRun({
    required this.a,
    required this.b,
    required this.basis,
    required this.c,
    required this.changed,
    required this.computedAt,
    required this.n,
    required this.skus,
    required this.warehouseId,
    required this.windowDays,
  });

  factory VelocityRun.fromJson(Map<String, dynamic> json) => VelocityRun(
        a: (json['a'] as num).toInt(),
        b: (json['b'] as num).toInt(),
        basis: json['basis'] as String,
        c: (json['c'] as num).toInt(),
        changed: (json['changed'] as num).toInt(),
        computedAt: json['computedAt'] as String,
        n: (json['n'] as num).toInt(),
        skus: (json['skus'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
        windowDays: (json['windowDays'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'a': a,
        'b': b,
        'basis': basis,
        'c': c,
        'changed': changed,
        'computedAt': computedAt,
        'n': n,
        'skus': skus,
        'warehouseId': warehouseId,
        'windowDays': windowDays,
      };
}

class VelocityRunDto {
  final int warehouseId;

  const VelocityRunDto({
    required this.warehouseId,
  });

  factory VelocityRunDto.fromJson(Map<String, dynamic> json) => VelocityRunDto(
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'warehouseId': warehouseId,
      };
}

/// A vendor's receipts in a month.
class VendorAccuracy {
  /// Lines as expected, in percent of lines (100 with no lines)
  final double lineAccuracyPct;
  final int lines;
  final int linesAsExpected;
  /// YYYY-MM
  final String month;
  final int shipments;
  /// Shipments with no difference
  final int shipmentsAsExpected;
  final int unitsDamaged;
  final int unitsExpected;
  final int unitsExtra;
  final int unitsOver;
  final int unitsReceived;
  final int unitsShort;
  final int? vendorCompanyId;
  final String vendorName;

  const VendorAccuracy({
    required this.lineAccuracyPct,
    required this.lines,
    required this.linesAsExpected,
    required this.month,
    required this.shipments,
    required this.shipmentsAsExpected,
    required this.unitsDamaged,
    required this.unitsExpected,
    required this.unitsExtra,
    required this.unitsOver,
    required this.unitsReceived,
    required this.unitsShort,
    this.vendorCompanyId,
    required this.vendorName,
  });

  factory VendorAccuracy.fromJson(Map<String, dynamic> json) => VendorAccuracy(
        lineAccuracyPct: (json['lineAccuracyPct'] as num).toDouble(),
        lines: (json['lines'] as num).toInt(),
        linesAsExpected: (json['linesAsExpected'] as num).toInt(),
        month: json['month'] as String,
        shipments: (json['shipments'] as num).toInt(),
        shipmentsAsExpected: (json['shipmentsAsExpected'] as num).toInt(),
        unitsDamaged: (json['unitsDamaged'] as num).toInt(),
        unitsExpected: (json['unitsExpected'] as num).toInt(),
        unitsExtra: (json['unitsExtra'] as num).toInt(),
        unitsOver: (json['unitsOver'] as num).toInt(),
        unitsReceived: (json['unitsReceived'] as num).toInt(),
        unitsShort: (json['unitsShort'] as num).toInt(),
        vendorCompanyId: json['vendorCompanyId'] == null ? null : (json['vendorCompanyId'] as num).toInt(),
        vendorName: json['vendorName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'lineAccuracyPct': lineAccuracyPct,
        'lines': lines,
        'linesAsExpected': linesAsExpected,
        'month': month,
        'shipments': shipments,
        'shipmentsAsExpected': shipmentsAsExpected,
        'unitsDamaged': unitsDamaged,
        'unitsExpected': unitsExpected,
        'unitsExtra': unitsExtra,
        'unitsOver': unitsOver,
        'unitsReceived': unitsReceived,
        'unitsShort': unitsShort,
        if (vendorCompanyId != null) 'vendorCompanyId': vendorCompanyId,
        'vendorName': vendorName,
      };
}

/// The packing list of a vendor return: what goes back, by lot, with the vendor's RMA number.
class VendorPackingList {
  final ManifestAddress? shipFrom;
  final ManifestAddress? shipTo;
  final VendorReturn vendorReturn;

  const VendorPackingList({
    this.shipFrom,
    this.shipTo,
    required this.vendorReturn,
  });

  factory VendorPackingList.fromJson(Map<String, dynamic> json) => VendorPackingList(
        shipFrom: json['shipFrom'] == null ? null : ManifestAddress.fromJson(json['shipFrom'] as Map<String, dynamic>),
        shipTo: json['shipTo'] == null ? null : ManifestAddress.fromJson(json['shipTo'] as Map<String, dynamic>),
        vendorReturn: VendorReturn.fromJson(json['vendorReturn'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        if (shipFrom != null) 'shipFrom': shipFrom?.toJson(),
        if (shipTo != null) 'shipTo': shipTo?.toJson(),
        'vendorReturn': vendorReturn.toJson(),
      };
}

class VendorReturn {
  final int? carrierId;
  final String? carrierName;
  final DateTime? closedAt;
  final DateTime? createdAt;
  /// The credit the vendor gave, entered on close
  final double? creditAmount;
  final int id;
  final List<VendorReturnLine> lines;
  /// The shipping load it is picked onto
  final int? loadId;
  final String? note;
  final int qty;
  /// RTV-00004
  final String rtvNumber;
  final DateTime? shipDate;
  final DateTime? shippedAt;
  /// DRAFT, PICKING, SHIPPED, CLOSED or CANCELLED
  final String status;
  /// At the lots' cost
  final double value;
  final int vendorId;
  final String? vendorName;
  /// The vendor's own authorization
  final String? vendorRmaNumber;
  final int warehouseId;

  const VendorReturn({
    this.carrierId,
    this.carrierName,
    this.closedAt,
    this.createdAt,
    this.creditAmount,
    required this.id,
    required this.lines,
    this.loadId,
    this.note,
    required this.qty,
    required this.rtvNumber,
    this.shipDate,
    this.shippedAt,
    required this.status,
    required this.value,
    required this.vendorId,
    this.vendorName,
    this.vendorRmaNumber,
    required this.warehouseId,
  });

  factory VendorReturn.fromJson(Map<String, dynamic> json) => VendorReturn(
        carrierId: json['carrierId'] == null ? null : (json['carrierId'] as num).toInt(),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        closedAt: json['closedAt'] == null ? null : DateTime.parse(json['closedAt'] as String),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        creditAmount: json['creditAmount'] == null ? null : (json['creditAmount'] as num).toDouble(),
        id: (json['id'] as num).toInt(),
        lines: (json['lines'] as List<dynamic>).map((e) => VendorReturnLine.fromJson(e as Map<String, dynamic>)).toList(),
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        qty: (json['qty'] as num).toInt(),
        rtvNumber: json['rtvNumber'] as String,
        shipDate: json['shipDate'] == null ? null : DateTime.parse(json['shipDate'] as String),
        shippedAt: json['shippedAt'] == null ? null : DateTime.parse(json['shippedAt'] as String),
        status: json['status'] as String,
        value: (json['value'] as num).toDouble(),
        vendorId: (json['vendorId'] as num).toInt(),
        vendorName: json['vendorName'] == null ? null : json['vendorName'] as String,
        vendorRmaNumber: json['vendorRmaNumber'] == null ? null : json['vendorRmaNumber'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierId != null) 'carrierId': carrierId,
        if (carrierName != null) 'carrierName': carrierName,
        if (closedAt != null) 'closedAt': closedAt?.toUtc().toIso8601String(),
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (creditAmount != null) 'creditAmount': creditAmount,
        'id': id,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (loadId != null) 'loadId': loadId,
        if (note != null) 'note': note,
        'qty': qty,
        'rtvNumber': rtvNumber,
        if (shipDate != null) 'shipDate': shipDate?.toUtc().toIso8601String(),
        if (shippedAt != null) 'shippedAt': shippedAt?.toUtc().toIso8601String(),
        'status': status,
        'value': value,
        'vendorId': vendorId,
        if (vendorName != null) 'vendorName': vendorName,
        if (vendorRmaNumber != null) 'vendorRmaNumber': vendorRmaNumber,
        'warehouseId': warehouseId,
      };
}

/// A new vendor return (`POST /vendor-returns`).
class VendorReturnDto {
  final int? carrierId;
  final List<VendorReturnLineDto> lines;
  final String? note;
  final DateTime? shipDate;
  /// A company that is a vendor
  final int vendorId;
  final String? vendorRmaNumber;
  final int warehouseId;

  const VendorReturnDto({
    this.carrierId,
    required this.lines,
    this.note,
    this.shipDate,
    required this.vendorId,
    this.vendorRmaNumber,
    required this.warehouseId,
  });

  factory VendorReturnDto.fromJson(Map<String, dynamic> json) => VendorReturnDto(
        carrierId: json['carrierId'] == null ? null : (json['carrierId'] as num).toInt(),
        lines: (json['lines'] as List<dynamic>).map((e) => VendorReturnLineDto.fromJson(e as Map<String, dynamic>)).toList(),
        note: json['note'] == null ? null : json['note'] as String,
        shipDate: json['shipDate'] == null ? null : DateTime.parse(json['shipDate'] as String),
        vendorId: (json['vendorId'] as num).toInt(),
        vendorRmaNumber: json['vendorRmaNumber'] == null ? null : json['vendorRmaNumber'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierId != null) 'carrierId': carrierId,
        'lines': lines.map((e) => e.toJson()).toList(),
        if (note != null) 'note': note,
        if (shipDate != null) 'shipDate': shipDate?.toUtc().toIso8601String(),
        'vendorId': vendorId,
        if (vendorRmaNumber != null) 'vendorRmaNumber': vendorRmaNumber,
        'warehouseId': warehouseId,
      };
}

class VendorReturnLine {
  final int id;
  final String? itemName;
  final String? lotCode;
  final int lotId;
  final String? note;
  final int? pickId;
  /// PENDING, PICKED or CANCELLED
  final String? pickStatus;
  final int qty;
  /// RETURN, QC_FAILED, RECALL, DAMAGE, EXPIRED or OTHER
  final String reason;
  /// The serials shipped, once it left
  final List<String> serials;
  final String sku;
  final String? sourceRef;
  final String? storageName;
  final double? unitCost;

  const VendorReturnLine({
    required this.id,
    this.itemName,
    this.lotCode,
    required this.lotId,
    this.note,
    this.pickId,
    this.pickStatus,
    required this.qty,
    required this.reason,
    required this.serials,
    required this.sku,
    this.sourceRef,
    this.storageName,
    this.unitCost,
  });

  factory VendorReturnLine.fromJson(Map<String, dynamic> json) => VendorReturnLine(
        id: (json['id'] as num).toInt(),
        itemName: json['itemName'] == null ? null : json['itemName'] as String,
        lotCode: json['lotCode'] == null ? null : json['lotCode'] as String,
        lotId: (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        pickId: json['pickId'] == null ? null : (json['pickId'] as num).toInt(),
        pickStatus: json['pickStatus'] == null ? null : json['pickStatus'] as String,
        qty: (json['qty'] as num).toInt(),
        reason: json['reason'] as String,
        serials: (json['serials'] as List<dynamic>).map((e) => e as String).toList(),
        sku: json['sku'] as String,
        sourceRef: json['sourceRef'] == null ? null : json['sourceRef'] as String,
        storageName: json['storageName'] == null ? null : json['storageName'] as String,
        unitCost: json['unitCost'] == null ? null : (json['unitCost'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        if (itemName != null) 'itemName': itemName,
        if (lotCode != null) 'lotCode': lotCode,
        'lotId': lotId,
        if (note != null) 'note': note,
        if (pickId != null) 'pickId': pickId,
        if (pickStatus != null) 'pickStatus': pickStatus,
        'qty': qty,
        'reason': reason,
        'serials': serials,
        'sku': sku,
        if (sourceRef != null) 'sourceRef': sourceRef,
        if (storageName != null) 'storageName': storageName,
        if (unitCost != null) 'unitCost': unitCost,
      };
}

class VendorReturnLineDto {
  final int lotId;
  /// Why stock that isn't held goes back (overstock), required for it
  final String? note;
  /// Base units (the whole lot when left out)
  final int? qty;
  /// RETURN, QC_FAILED, RECALL, DAMAGE, EXPIRED or OTHER (from the lot's hold when left out)
  final String? reason;

  const VendorReturnLineDto({
    required this.lotId,
    this.note,
    this.qty,
    this.reason,
  });

  factory VendorReturnLineDto.fromJson(Map<String, dynamic> json) => VendorReturnLineDto(
        lotId: (json['lotId'] as num).toInt(),
        note: json['note'] == null ? null : json['note'] as String,
        qty: json['qty'] == null ? null : (json['qty'] as num).toInt(),
        reason: json['reason'] == null ? null : json['reason'] as String,
      );

  Map<String, dynamic> toJson() => {
        'lotId': lotId,
        if (note != null) 'note': note,
        if (qty != null) 'qty': qty,
        if (reason != null) 'reason': reason,
      };
}

/// A status change (`PUT /vendor-returns/{id}/status`): PICKING, SHIPPED, CLOSED or CANCELLED.
class VendorReturnStatusDto {
  /// On CLOSED: the credit the vendor gave (the WMS posts nothing for it)
  final double? creditAmount;
  final String status;

  const VendorReturnStatusDto({
    this.creditAmount,
    required this.status,
  });

  factory VendorReturnStatusDto.fromJson(Map<String, dynamic> json) => VendorReturnStatusDto(
        creditAmount: json['creditAmount'] == null ? null : (json['creditAmount'] as num).toDouble(),
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (creditAmount != null) 'creditAmount': creditAmount,
        'status': status,
      };
}

class VendorReturnsReport {
  final List<VendorReturnsReportRow> rows;
  /// Stock waiting on an RTV_PENDING hold, not yet on a vendor return
  final int waitingUnits;
  final double waitingValue;

  const VendorReturnsReport({
    required this.rows,
    required this.waitingUnits,
    required this.waitingValue,
  });

  factory VendorReturnsReport.fromJson(Map<String, dynamic> json) => VendorReturnsReport(
        rows: (json['rows'] as List<dynamic>).map((e) => VendorReturnsReportRow.fromJson(e as Map<String, dynamic>)).toList(),
        waitingUnits: (json['waitingUnits'] as num).toInt(),
        waitingValue: (json['waitingValue'] as num).toDouble(),
      );

  Map<String, dynamic> toJson() => {
        'rows': rows.map((e) => e.toJson()).toList(),
        'waitingUnits': waitingUnits,
        'waitingValue': waitingValue,
      };
}

/// A row of the vendor returns report (`GET /reports/vendor-returns`).
class VendorReturnsReportRow {
  /// Credits confirmed on the closed returns
  final double creditReceived;
  final String reason;
  final int returns;
  final int units;
  /// What was sent, at its cost (the RTV rows)
  final double valueShipped;
  final int vendorId;
  final String? vendorName;

  const VendorReturnsReportRow({
    required this.creditReceived,
    required this.reason,
    required this.returns,
    required this.units,
    required this.valueShipped,
    required this.vendorId,
    this.vendorName,
  });

  factory VendorReturnsReportRow.fromJson(Map<String, dynamic> json) => VendorReturnsReportRow(
        creditReceived: (json['creditReceived'] as num).toDouble(),
        reason: json['reason'] as String,
        returns: (json['returns'] as num).toInt(),
        units: (json['units'] as num).toInt(),
        valueShipped: (json['valueShipped'] as num).toDouble(),
        vendorId: (json['vendorId'] as num).toInt(),
        vendorName: json['vendorName'] == null ? null : json['vendorName'] as String,
      );

  Map<String, dynamic> toJson() => {
        'creditReceived': creditReceived,
        'reason': reason,
        'returns': returns,
        'units': units,
        'valueShipped': valueShipped,
        'vendorId': vendorId,
        if (vendorName != null) 'vendorName': vendorName,
      };
}

class Warehouse {
  final bool? active;
  final int? addressId;
  final DateTime? createdAt;
  final int? createdBy;
  /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  final int id;
  final String name;
  final DateTime? updatedAt;
  final int? updatedBy;

  const Warehouse({
    this.active,
    this.addressId,
    this.createdAt,
    this.createdBy,
    required this.id,
    required this.name,
    this.updatedAt,
    this.updatedBy,
  });

  factory Warehouse.fromJson(Map<String, dynamic> json) => Warehouse(
        active: json['active'] == null ? null : json['active'] as bool,
        addressId: json['addressId'] == null ? null : (json['addressId'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        name: json['name'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (addressId != null) 'addressId': addressId,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'id': id,
        'name': name,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
      };
}

class WarehouseDockSettings {
  /// Closures not yet over
  final List<DockClosure> closures;
  final List<DockSettings> docks;
  final String timeZone;
  final int warehouseId;

  const WarehouseDockSettings({
    required this.closures,
    required this.docks,
    required this.timeZone,
    required this.warehouseId,
  });

  factory WarehouseDockSettings.fromJson(Map<String, dynamic> json) => WarehouseDockSettings(
        closures: (json['closures'] as List<dynamic>).map((e) => DockClosure.fromJson(e as Map<String, dynamic>)).toList(),
        docks: (json['docks'] as List<dynamic>).map((e) => DockSettings.fromJson(e as Map<String, dynamic>)).toList(),
        timeZone: json['timeZone'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'closures': closures.map((e) => e.toJson()).toList(),
        'docks': docks.map((e) => e.toJson()).toList(),
        'timeZone': timeZone,
        'warehouseId': warehouseId,
      };
}

class WarehouseDto {
  final bool? active;
  final AddressDto? address;
  final DateTime? createdAt;
  final int? createdBy;
  /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
  final int id;
  final String name;
  final DateTime? updatedAt;
  final int? updatedBy;

  const WarehouseDto({
    this.active,
    this.address,
    this.createdAt,
    this.createdBy,
    required this.id,
    required this.name,
    this.updatedAt,
    this.updatedBy,
  });

  factory WarehouseDto.fromJson(Map<String, dynamic> json) => WarehouseDto(
        active: json['active'] == null ? null : json['active'] as bool,
        address: json['address'] == null ? null : AddressDto.fromJson(json['address'] as Map<String, dynamic>),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        name: json['name'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (address != null) 'address': address?.toJson(),
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'id': id,
        'name': name,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
      };
}

/// A warehouse's floor map: its size, and every storage space and dock (placed or not).
class WarehouseLayout {
  final List<DockView> docks;
  final int? layoutHeight;
  /// The published layout version the size comes from
  final int? layoutVersionId;
  /// `None` until the layout size is set
  final int? layoutWidth;
  final List<MapStorage> storage;
  final int warehouseId;

  const WarehouseLayout({
    required this.docks,
    this.layoutHeight,
    this.layoutVersionId,
    this.layoutWidth,
    required this.storage,
    required this.warehouseId,
  });

  factory WarehouseLayout.fromJson(Map<String, dynamic> json) => WarehouseLayout(
        docks: (json['docks'] as List<dynamic>).map((e) => DockView.fromJson(e as Map<String, dynamic>)).toList(),
        layoutHeight: json['layoutHeight'] == null ? null : (json['layoutHeight'] as num).toInt(),
        layoutVersionId: json['layoutVersionId'] == null ? null : (json['layoutVersionId'] as num).toInt(),
        layoutWidth: json['layoutWidth'] == null ? null : (json['layoutWidth'] as num).toInt(),
        storage: (json['storage'] as List<dynamic>).map((e) => MapStorage.fromJson(e as Map<String, dynamic>)).toList(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'docks': docks.map((e) => e.toJson()).toList(),
        if (layoutHeight != null) 'layoutHeight': layoutHeight,
        if (layoutVersionId != null) 'layoutVersionId': layoutVersionId,
        if (layoutWidth != null) 'layoutWidth': layoutWidth,
        'storage': storage.map((e) => e.toJson()).toList(),
        'warehouseId': warehouseId,
      };
}

class WarehouseSummary {
  final bool? active;
  final String address;
  final int? addressId;
  final DateTime? createdAt;
  final int? createdBy;
  final int id;
  final String name;
  final DateTime? updatedAt;
  final int? updatedBy;

  const WarehouseSummary({
    this.active,
    required this.address,
    this.addressId,
    this.createdAt,
    this.createdBy,
    required this.id,
    required this.name,
    this.updatedAt,
    this.updatedBy,
  });

  factory WarehouseSummary.fromJson(Map<String, dynamic> json) => WarehouseSummary(
        active: json['active'] == null ? null : json['active'] as bool,
        address: json['address'] as String,
        addressId: json['addressId'] == null ? null : (json['addressId'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        name: json['name'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        'address': address,
        if (addressId != null) 'addressId': addressId,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'id': id,
        'name': name,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
      };
}

class Wave {
  final int clusterSize;
  final DateTime? createdAt;
  final DateTime? cutoffAt;
  final DateTime? finishedAt;
  final int id;
  final String name;
  final int orders;
  final DateTime? releasedAt;
  final String? releasedByName;
  /// PLANNED, RELEASED, PICKING, DONE or CANCELLED
  final String status;
  final String strategy;
  final int tasksDone;
  /// Open, assigned or in progress
  final int tasksLeft;
  final int tasksShort;
  final int tasksTotal;
  final int? templateId;
  final int warehouseId;

  const Wave({
    required this.clusterSize,
    this.createdAt,
    this.cutoffAt,
    this.finishedAt,
    required this.id,
    required this.name,
    required this.orders,
    this.releasedAt,
    this.releasedByName,
    required this.status,
    required this.strategy,
    required this.tasksDone,
    required this.tasksLeft,
    required this.tasksShort,
    required this.tasksTotal,
    this.templateId,
    required this.warehouseId,
  });

  factory Wave.fromJson(Map<String, dynamic> json) => Wave(
        clusterSize: (json['clusterSize'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        cutoffAt: json['cutoffAt'] == null ? null : DateTime.parse(json['cutoffAt'] as String),
        finishedAt: json['finishedAt'] == null ? null : DateTime.parse(json['finishedAt'] as String),
        id: (json['id'] as num).toInt(),
        name: json['name'] as String,
        orders: (json['orders'] as num).toInt(),
        releasedAt: json['releasedAt'] == null ? null : DateTime.parse(json['releasedAt'] as String),
        releasedByName: json['releasedByName'] == null ? null : json['releasedByName'] as String,
        status: json['status'] as String,
        strategy: json['strategy'] as String,
        tasksDone: (json['tasksDone'] as num).toInt(),
        tasksLeft: (json['tasksLeft'] as num).toInt(),
        tasksShort: (json['tasksShort'] as num).toInt(),
        tasksTotal: (json['tasksTotal'] as num).toInt(),
        templateId: json['templateId'] == null ? null : (json['templateId'] as num).toInt(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'clusterSize': clusterSize,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (cutoffAt != null) 'cutoffAt': cutoffAt?.toUtc().toIso8601String(),
        if (finishedAt != null) 'finishedAt': finishedAt?.toUtc().toIso8601String(),
        'id': id,
        'name': name,
        'orders': orders,
        if (releasedAt != null) 'releasedAt': releasedAt?.toUtc().toIso8601String(),
        if (releasedByName != null) 'releasedByName': releasedByName,
        'status': status,
        'strategy': strategy,
        'tasksDone': tasksDone,
        'tasksLeft': tasksLeft,
        'tasksShort': tasksShort,
        'tasksTotal': tasksTotal,
        if (templateId != null) 'templateId': templateId,
        'warehouseId': warehouseId,
      };
}

class WaveDetail {
  final List<WaveProgress> byPicker;
  final List<WaveProgress> byZone;
  final List<WaveOrderProgress> orders;
  final Wave wave;

  const WaveDetail({
    required this.byPicker,
    required this.byZone,
    required this.orders,
    required this.wave,
  });

  factory WaveDetail.fromJson(Map<String, dynamic> json) => WaveDetail(
        byPicker: (json['byPicker'] as List<dynamic>).map((e) => WaveProgress.fromJson(e as Map<String, dynamic>)).toList(),
        byZone: (json['byZone'] as List<dynamic>).map((e) => WaveProgress.fromJson(e as Map<String, dynamic>)).toList(),
        orders: (json['orders'] as List<dynamic>).map((e) => WaveOrderProgress.fromJson(e as Map<String, dynamic>)).toList(),
        wave: Wave.fromJson(json['wave'] as Map<String, dynamic>),
      );

  Map<String, dynamic> toJson() => {
        'byPicker': byPicker.map((e) => e.toJson()).toList(),
        'byZone': byZone.map((e) => e.toJson()).toList(),
        'orders': orders.map((e) => e.toJson()).toList(),
        'wave': wave.toJson(),
      };
}

class WaveDto {
  /// Totes per picker for CLUSTER; default the template's, else 4
  final int? clusterSize;
  /// When the wave must be picked by (WAVE_AT_RISK before it); default: the template's cutoff today
  final DateTime? cutoffAt;
  /// Default: the template's name and the time
  final String? name;
  final WaveRules? rules;
  /// Default: the template's, else DISCRETE
  final String? strategy;
  final int? templateId;

  const WaveDto({
    this.clusterSize,
    this.cutoffAt,
    this.name,
    this.rules,
    this.strategy,
    this.templateId,
  });

  factory WaveDto.fromJson(Map<String, dynamic> json) => WaveDto(
        clusterSize: json['clusterSize'] == null ? null : (json['clusterSize'] as num).toInt(),
        cutoffAt: json['cutoffAt'] == null ? null : DateTime.parse(json['cutoffAt'] as String),
        name: json['name'] == null ? null : json['name'] as String,
        rules: json['rules'] == null ? null : WaveRules.fromJson(json['rules'] as Map<String, dynamic>),
        strategy: json['strategy'] == null ? null : json['strategy'] as String,
        templateId: json['templateId'] == null ? null : (json['templateId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (clusterSize != null) 'clusterSize': clusterSize,
        if (cutoffAt != null) 'cutoffAt': cutoffAt?.toUtc().toIso8601String(),
        if (name != null) 'name': name,
        if (rules != null) 'rules': rules?.toJson(),
        if (strategy != null) 'strategy': strategy,
        if (templateId != null) 'templateId': templateId,
      };
}

/// An order a wave would take, with what is left to pick of it on open loads.
class WaveOrder {
  final String? carrierName;
  final String? customerName;
  /// Load lines with something left to pick
  final int lines;
  final int orderId;
  final String orderNumber;
  final int priority;
  /// Base units left to pick
  final int qty;
  final DateTime? requestedShipDate;
  final String? shipMethod;
  final String status;

  const WaveOrder({
    this.carrierName,
    this.customerName,
    required this.lines,
    required this.orderId,
    required this.orderNumber,
    required this.priority,
    required this.qty,
    this.requestedShipDate,
    this.shipMethod,
    required this.status,
  });

  factory WaveOrder.fromJson(Map<String, dynamic> json) => WaveOrder(
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        customerName: json['customerName'] == null ? null : json['customerName'] as String,
        lines: (json['lines'] as num).toInt(),
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        priority: (json['priority'] as num).toInt(),
        qty: (json['qty'] as num).toInt(),
        requestedShipDate: json['requestedShipDate'] == null ? null : DateTime.parse(json['requestedShipDate'] as String),
        shipMethod: json['shipMethod'] == null ? null : json['shipMethod'] as String,
        status: json['status'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (carrierName != null) 'carrierName': carrierName,
        if (customerName != null) 'customerName': customerName,
        'lines': lines,
        'orderId': orderId,
        'orderNumber': orderNumber,
        'priority': priority,
        'qty': qty,
        if (requestedShipDate != null) 'requestedShipDate': requestedShipDate?.toUtc().toIso8601String(),
        if (shipMethod != null) 'shipMethod': shipMethod,
        'status': status,
      };
}

class WaveOrderProgress {
  final int orderId;
  final String orderNumber;
  final String status;
  final int tasksLeft;
  final int tasksTotal;
  final String? toteScanCode;

  const WaveOrderProgress({
    required this.orderId,
    required this.orderNumber,
    required this.status,
    required this.tasksLeft,
    required this.tasksTotal,
    this.toteScanCode,
  });

  factory WaveOrderProgress.fromJson(Map<String, dynamic> json) => WaveOrderProgress(
        orderId: (json['orderId'] as num).toInt(),
        orderNumber: json['orderNumber'] as String,
        status: json['status'] as String,
        tasksLeft: (json['tasksLeft'] as num).toInt(),
        tasksTotal: (json['tasksTotal'] as num).toInt(),
        toteScanCode: json['toteScanCode'] == null ? null : json['toteScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        'orderId': orderId,
        'orderNumber': orderNumber,
        'status': status,
        'tasksLeft': tasksLeft,
        'tasksTotal': tasksTotal,
        if (toteScanCode != null) 'toteScanCode': toteScanCode,
      };
}

class WavePreview {
  /// At least one task per line; more where a line takes several lots
  final int estimatedTasks;
  final int lines;
  final List<WaveOrder> orders;
  final int qty;

  const WavePreview({
    required this.estimatedTasks,
    required this.lines,
    required this.orders,
    required this.qty,
  });

  factory WavePreview.fromJson(Map<String, dynamic> json) => WavePreview(
        estimatedTasks: (json['estimatedTasks'] as num).toInt(),
        lines: (json['lines'] as num).toInt(),
        orders: (json['orders'] as List<dynamic>).map((e) => WaveOrder.fromJson(e as Map<String, dynamic>)).toList(),
        qty: (json['qty'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'estimatedTasks': estimatedTasks,
        'lines': lines,
        'orders': orders.map((e) => e.toJson()).toList(),
        'qty': qty,
      };
}

/// Task counts of a wave for one zone or one picker.
class WaveProgress {
  final int done;
  /// The storage region, or the picker's name; null: no region, or not assigned
  final String? key;
  final int left;
  final int short;
  final int total;

  const WaveProgress({
    required this.done,
    this.key,
    required this.left,
    required this.short,
    required this.total,
  });

  factory WaveProgress.fromJson(Map<String, dynamic> json) => WaveProgress(
        done: (json['done'] as num).toInt(),
        key: json['key'] == null ? null : json['key'] as String,
        left: (json['left'] as num).toInt(),
        short: (json['short'] as num).toInt(),
        total: (json['total'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'done': done,
        if (key != null) 'key': key,
        'left': left,
        'short': short,
        'total': total,
      };
}

/// Which orders a wave takes. Every rule left out matches everything.
class WaveRules {
  final int? carrierCompanyId;
  /// Stop adding orders before the wave passes this many lines
  final int? maxLines;
  final int? maxOrders;
  /// Orders of this priority or more urgent (1 is most urgent)
  final int? maxPriority;
  /// Only these orders (still checked to be pickable)
  final List<int>? orderIds;
  /// Orders due to ship on or before this day
  final String? shipBy;
  final String? shipMethod;
  final int warehouseId;

  const WaveRules({
    this.carrierCompanyId,
    this.maxLines,
    this.maxOrders,
    this.maxPriority,
    this.orderIds,
    this.shipBy,
    this.shipMethod,
    required this.warehouseId,
  });

  factory WaveRules.fromJson(Map<String, dynamic> json) => WaveRules(
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        maxLines: json['maxLines'] == null ? null : (json['maxLines'] as num).toInt(),
        maxOrders: json['maxOrders'] == null ? null : (json['maxOrders'] as num).toInt(),
        maxPriority: json['maxPriority'] == null ? null : (json['maxPriority'] as num).toInt(),
        orderIds: json['orderIds'] == null ? null : (json['orderIds'] as List<dynamic>).map((e) => (e as num).toInt()).toList(),
        shipBy: json['shipBy'] == null ? null : json['shipBy'] as String,
        shipMethod: json['shipMethod'] == null ? null : json['shipMethod'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (maxLines != null) 'maxLines': maxLines,
        if (maxOrders != null) 'maxOrders': maxOrders,
        if (maxPriority != null) 'maxPriority': maxPriority,
        if (orderIds != null) 'orderIds': orderIds,
        if (shipBy != null) 'shipBy': shipBy,
        if (shipMethod != null) 'shipMethod': shipMethod,
        'warehouseId': warehouseId,
      };
}

class WaveTemplate {
  final int? carrierCompanyId;
  final int? clusterSize;
  /// HH:MM on the warehouse's clock (its `time_zone`)
  final String? cutoffTime;
  final int id;
  final int? maxLines;
  final int? maxOrders;
  final int? maxPriority;
  final String name;
  final String? shipMethod;
  final int? shipWithinDays;
  final String strategy;
  final int warehouseId;

  const WaveTemplate({
    this.carrierCompanyId,
    this.clusterSize,
    this.cutoffTime,
    required this.id,
    this.maxLines,
    this.maxOrders,
    this.maxPriority,
    required this.name,
    this.shipMethod,
    this.shipWithinDays,
    required this.strategy,
    required this.warehouseId,
  });

  factory WaveTemplate.fromJson(Map<String, dynamic> json) => WaveTemplate(
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        clusterSize: json['clusterSize'] == null ? null : (json['clusterSize'] as num).toInt(),
        cutoffTime: json['cutoffTime'] == null ? null : json['cutoffTime'] as String,
        id: (json['id'] as num).toInt(),
        maxLines: json['maxLines'] == null ? null : (json['maxLines'] as num).toInt(),
        maxOrders: json['maxOrders'] == null ? null : (json['maxOrders'] as num).toInt(),
        maxPriority: json['maxPriority'] == null ? null : (json['maxPriority'] as num).toInt(),
        name: json['name'] as String,
        shipMethod: json['shipMethod'] == null ? null : json['shipMethod'] as String,
        shipWithinDays: json['shipWithinDays'] == null ? null : (json['shipWithinDays'] as num).toInt(),
        strategy: json['strategy'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (clusterSize != null) 'clusterSize': clusterSize,
        if (cutoffTime != null) 'cutoffTime': cutoffTime,
        'id': id,
        if (maxLines != null) 'maxLines': maxLines,
        if (maxOrders != null) 'maxOrders': maxOrders,
        if (maxPriority != null) 'maxPriority': maxPriority,
        'name': name,
        if (shipMethod != null) 'shipMethod': shipMethod,
        if (shipWithinDays != null) 'shipWithinDays': shipWithinDays,
        'strategy': strategy,
        'warehouseId': warehouseId,
      };
}

class WaveTemplateDto {
  final int? carrierCompanyId;
  final int? clusterSize;
  final String? cutoffTime;
  final int? maxLines;
  final int? maxOrders;
  final int? maxPriority;
  final String name;
  final String? shipMethod;
  final int? shipWithinDays;
  final String? strategy;
  final int warehouseId;

  const WaveTemplateDto({
    this.carrierCompanyId,
    this.clusterSize,
    this.cutoffTime,
    this.maxLines,
    this.maxOrders,
    this.maxPriority,
    required this.name,
    this.shipMethod,
    this.shipWithinDays,
    this.strategy,
    required this.warehouseId,
  });

  factory WaveTemplateDto.fromJson(Map<String, dynamic> json) => WaveTemplateDto(
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        clusterSize: json['clusterSize'] == null ? null : (json['clusterSize'] as num).toInt(),
        cutoffTime: json['cutoffTime'] == null ? null : json['cutoffTime'] as String,
        maxLines: json['maxLines'] == null ? null : (json['maxLines'] as num).toInt(),
        maxOrders: json['maxOrders'] == null ? null : (json['maxOrders'] as num).toInt(),
        maxPriority: json['maxPriority'] == null ? null : (json['maxPriority'] as num).toInt(),
        name: json['name'] as String,
        shipMethod: json['shipMethod'] == null ? null : json['shipMethod'] as String,
        shipWithinDays: json['shipWithinDays'] == null ? null : (json['shipWithinDays'] as num).toInt(),
        strategy: json['strategy'] == null ? null : json['strategy'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (clusterSize != null) 'clusterSize': clusterSize,
        if (cutoffTime != null) 'cutoffTime': cutoffTime,
        if (maxLines != null) 'maxLines': maxLines,
        if (maxOrders != null) 'maxOrders': maxOrders,
        if (maxPriority != null) 'maxPriority': maxPriority,
        'name': name,
        if (shipMethod != null) 'shipMethod': shipMethod,
        if (shipWithinDays != null) 'shipWithinDays': shipWithinDays,
        if (strategy != null) 'strategy': strategy,
        'warehouseId': warehouseId,
      };
}

class Webhook {
  final DateTime? createdAt;
  /// Comma-separated event names, or `*`
  final String events;
  final int id;
  final String? lastDetail;
  /// The last delivery's status (SENT or FAILED)
  final String? lastStatus;
  final String name;
  final String url;

  const Webhook({
    this.createdAt,
    required this.events,
    required this.id,
    this.lastDetail,
    this.lastStatus,
    required this.name,
    required this.url,
  });

  factory Webhook.fromJson(Map<String, dynamic> json) => Webhook(
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        events: json['events'] as String,
        id: (json['id'] as num).toInt(),
        lastDetail: json['lastDetail'] == null ? null : json['lastDetail'] as String,
        lastStatus: json['lastStatus'] == null ? null : json['lastStatus'] as String,
        name: json['name'] as String,
        url: json['url'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        'events': events,
        'id': id,
        if (lastDetail != null) 'lastDetail': lastDetail,
        if (lastStatus != null) 'lastStatus': lastStatus,
        'name': name,
        'url': url,
      };
}

class WebhookDto {
  /// Event names (see `GET /api/integrations/events`); empty or `["*"]` for all
  final List<String>? events;
  final String name;
  final String url;

  const WebhookDto({
    this.events,
    required this.name,
    required this.url,
  });

  factory WebhookDto.fromJson(Map<String, dynamic> json) => WebhookDto(
        events: json['events'] == null ? null : (json['events'] as List<dynamic>).map((e) => e as String).toList(),
        name: json['name'] as String,
        url: json['url'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (events != null) 'events': events,
        'name': name,
        'url': url,
      };
}

/// What a work order needs at its assembly location, and what is there.
class WorkOrderLine {
  /// Stored at the assembly location now
  final int atAssembly;
  final int needed;
  final String sku;

  const WorkOrderLine({
    required this.atAssembly,
    required this.needed,
    required this.sku,
  });

  factory WorkOrderLine.fromJson(Map<String, dynamic> json) => WorkOrderLine(
        atAssembly: (json['atAssembly'] as num).toInt(),
        needed: (json['needed'] as num).toInt(),
        sku: json['sku'] as String,
      );

  Map<String, dynamic> toJson() => {
        'atAssembly': atAssembly,
        'needed': needed,
        'sku': sku,
      };
}

/// A piece of floor work.
class WorkTask {
  final int? countId;
  final String detail;
  /// `KIND:id`, to skip it in the next request
  final String key;
  /// PICK, MOVE, REPLENISH, RECEIVE, PUTAWAY, COUNT or YARD_MOVE
  final String kind;
  final int? loadId;
  /// Where to go
  final String? location;
  final int? palletId;
  final int? pickId;
  /// What to scan first: a pallet, lot or storage location
  final String? scanCode;
  /// ASSIGNED (claimed, not started) or IN_PROGRESS (started; resume it)
  final String status;
  /// The stored task (`/tasks/{id}`)
  final int? taskId;
  final String title;
  /// CLUSTER: the tote the pick goes into (design.md §17.6)
  final String? toteScanCode;

  const WorkTask({
    this.countId,
    required this.detail,
    required this.key,
    required this.kind,
    this.loadId,
    this.location,
    this.palletId,
    this.pickId,
    this.scanCode,
    required this.status,
    this.taskId,
    required this.title,
    this.toteScanCode,
  });

  factory WorkTask.fromJson(Map<String, dynamic> json) => WorkTask(
        countId: json['countId'] == null ? null : (json['countId'] as num).toInt(),
        detail: json['detail'] as String,
        key: json['key'] as String,
        kind: json['kind'] as String,
        loadId: json['loadId'] == null ? null : (json['loadId'] as num).toInt(),
        location: json['location'] == null ? null : json['location'] as String,
        palletId: json['palletId'] == null ? null : (json['palletId'] as num).toInt(),
        pickId: json['pickId'] == null ? null : (json['pickId'] as num).toInt(),
        scanCode: json['scanCode'] == null ? null : json['scanCode'] as String,
        status: json['status'] as String,
        taskId: json['taskId'] == null ? null : (json['taskId'] as num).toInt(),
        title: json['title'] as String,
        toteScanCode: json['toteScanCode'] == null ? null : json['toteScanCode'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (countId != null) 'countId': countId,
        'detail': detail,
        'key': key,
        'kind': kind,
        if (loadId != null) 'loadId': loadId,
        if (location != null) 'location': location,
        if (palletId != null) 'palletId': palletId,
        if (pickId != null) 'pickId': pickId,
        if (scanCode != null) 'scanCode': scanCode,
        'status': status,
        if (taskId != null) 'taskId': taskId,
        'title': title,
        if (toteScanCode != null) 'toteScanCode': toteScanCode,
      };
}

class Worker {
  /// METADATA: Active flag
  final bool? active;
  final int? addressId;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  /// Default shift number for the worker (1 = morning, 2 = swing, 3 = overnite)
  final int defaultShiftNumber;
  final int defaultWarehouseId;
  final int? id;
  final String? phoneNumber;
  /// Comma-separated list of skills (e.g. forklift, pallet jack, etc)
  final String skills;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  final int userId;

  const Worker({
    this.active,
    this.addressId,
    this.createdAt,
    this.createdBy,
    required this.defaultShiftNumber,
    required this.defaultWarehouseId,
    this.id,
    this.phoneNumber,
    required this.skills,
    this.updatedAt,
    this.updatedBy,
    required this.userId,
  });

  factory Worker.fromJson(Map<String, dynamic> json) => Worker(
        active: json['active'] == null ? null : json['active'] as bool,
        addressId: json['addressId'] == null ? null : (json['addressId'] as num).toInt(),
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        defaultShiftNumber: (json['defaultShiftNumber'] as num).toInt(),
        defaultWarehouseId: (json['defaultWarehouseId'] as num).toInt(),
        id: json['id'] == null ? null : (json['id'] as num).toInt(),
        phoneNumber: json['phoneNumber'] == null ? null : json['phoneNumber'] as String,
        skills: json['skills'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        userId: (json['userId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (addressId != null) 'addressId': addressId,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'defaultShiftNumber': defaultShiftNumber,
        'defaultWarehouseId': defaultWarehouseId,
        if (id != null) 'id': id,
        if (phoneNumber != null) 'phoneNumber': phoneNumber,
        'skills': skills,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'userId': userId,
      };
}

class WorkerKpis {
  /// Clocked in with a task in progress or on indirect work
  final int busy;
  /// Users clocked in now
  final int clockedIn;
  /// Clocked in with nothing going on (design.md §21.2)
  final int idle;
  /// Workers assigned to a shift running now
  final int onShift;

  const WorkerKpis({
    required this.busy,
    required this.clockedIn,
    required this.idle,
    required this.onShift,
  });

  factory WorkerKpis.fromJson(Map<String, dynamic> json) => WorkerKpis(
        busy: (json['busy'] as num).toInt(),
        clockedIn: (json['clockedIn'] as num).toInt(),
        idle: (json['idle'] as num).toInt(),
        onShift: (json['onShift'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'busy': busy,
        'clockedIn': clockedIn,
        'idle': idle,
        'onShift': onShift,
      };
}

class WorkerPin {
  /// The worker's badge code (the QR code on their badge). Optional: a worker without a badge
  /// gets a new random code. If given, it must match the badge the worker already has.
  final String? badgeCode;
  /// 4 to 8 digits. Stored as an Argon2 hash.
  final String badgePin;
  /// The id the mobile app shows in its Settings screen. Badge logins are accepted only from
  /// this device; registering again moves the badge to the new device.
  final String deviceId;

  const WorkerPin({
    this.badgeCode,
    required this.badgePin,
    required this.deviceId,
  });

  factory WorkerPin.fromJson(Map<String, dynamic> json) => WorkerPin(
        badgeCode: json['badgeCode'] == null ? null : json['badgeCode'] as String,
        badgePin: json['badgePin'] as String,
        deviceId: json['deviceId'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (badgeCode != null) 'badgeCode': badgeCode,
        'badgePin': badgePin,
        'deviceId': deviceId,
      };
}

class WorkerSummary {
  /// METADATA: Active flag
  final bool? active;
  final int? addressId;
  /// Badge (QR) code for the worker
  final String? badgeCode;
  final String? city;
  final String? country;
  /// METADATA: Created at timestamp
  final DateTime? createdAt;
  /// METADATA: Created by user id
  final int? createdBy;
  final int defaultShiftNumber;
  final int defaultWarehouseId;
  final String emailAddress;
  final String? firstName;
  final int id;
  final String? lastName;
  final String? phoneNumber;
  final String? postalCode;
  final String? region;
  final String? role;
  final String shift;
  final String skills;
  final String? state;
  final String? street1;
  final String? street2;
  /// METADATA: Updated at timestamp
  final DateTime? updatedAt;
  /// METADATA: Updated by user id
  final int? updatedBy;
  final int userId;
  final String username;
  final String warehouse;

  const WorkerSummary({
    this.active,
    this.addressId,
    this.badgeCode,
    this.city,
    this.country,
    this.createdAt,
    this.createdBy,
    required this.defaultShiftNumber,
    required this.defaultWarehouseId,
    required this.emailAddress,
    this.firstName,
    required this.id,
    this.lastName,
    this.phoneNumber,
    this.postalCode,
    this.region,
    this.role,
    required this.shift,
    required this.skills,
    this.state,
    this.street1,
    this.street2,
    this.updatedAt,
    this.updatedBy,
    required this.userId,
    required this.username,
    required this.warehouse,
  });

  factory WorkerSummary.fromJson(Map<String, dynamic> json) => WorkerSummary(
        active: json['active'] == null ? null : json['active'] as bool,
        addressId: json['addressId'] == null ? null : (json['addressId'] as num).toInt(),
        badgeCode: json['badgeCode'] == null ? null : json['badgeCode'] as String,
        city: json['city'] == null ? null : json['city'] as String,
        country: json['country'] == null ? null : json['country'] as String,
        createdAt: json['createdAt'] == null ? null : DateTime.parse(json['createdAt'] as String),
        createdBy: json['createdBy'] == null ? null : (json['createdBy'] as num).toInt(),
        defaultShiftNumber: (json['defaultShiftNumber'] as num).toInt(),
        defaultWarehouseId: (json['defaultWarehouseId'] as num).toInt(),
        emailAddress: json['emailAddress'] as String,
        firstName: json['firstName'] == null ? null : json['firstName'] as String,
        id: (json['id'] as num).toInt(),
        lastName: json['lastName'] == null ? null : json['lastName'] as String,
        phoneNumber: json['phoneNumber'] == null ? null : json['phoneNumber'] as String,
        postalCode: json['postalCode'] == null ? null : json['postalCode'] as String,
        region: json['region'] == null ? null : json['region'] as String,
        role: json['role'] == null ? null : json['role'] as String,
        shift: json['shift'] as String,
        skills: json['skills'] as String,
        state: json['state'] == null ? null : json['state'] as String,
        street1: json['street1'] == null ? null : json['street1'] as String,
        street2: json['street2'] == null ? null : json['street2'] as String,
        updatedAt: json['updatedAt'] == null ? null : DateTime.parse(json['updatedAt'] as String),
        updatedBy: json['updatedBy'] == null ? null : (json['updatedBy'] as num).toInt(),
        userId: (json['userId'] as num).toInt(),
        username: json['username'] as String,
        warehouse: json['warehouse'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (active != null) 'active': active,
        if (addressId != null) 'addressId': addressId,
        if (badgeCode != null) 'badgeCode': badgeCode,
        if (city != null) 'city': city,
        if (country != null) 'country': country,
        if (createdAt != null) 'createdAt': createdAt?.toUtc().toIso8601String(),
        if (createdBy != null) 'createdBy': createdBy,
        'defaultShiftNumber': defaultShiftNumber,
        'defaultWarehouseId': defaultWarehouseId,
        'emailAddress': emailAddress,
        if (firstName != null) 'firstName': firstName,
        'id': id,
        if (lastName != null) 'lastName': lastName,
        if (phoneNumber != null) 'phoneNumber': phoneNumber,
        if (postalCode != null) 'postalCode': postalCode,
        if (region != null) 'region': region,
        if (role != null) 'role': role,
        'shift': shift,
        'skills': skills,
        if (state != null) 'state': state,
        if (street1 != null) 'street1': street1,
        if (street2 != null) 'street2': street2,
        if (updatedAt != null) 'updatedAt': updatedAt?.toUtc().toIso8601String(),
        if (updatedBy != null) 'updatedBy': updatedBy,
        'userId': userId,
        'username': username,
        'warehouse': warehouse,
      };
}

/// What a worker may be given (`PUT /tasks/workers/{id}`).
class WorkerTasksDto {
  /// The kinds, in the order they get them; empty: by their role
  final List<String>? kinds;
  /// The storage regions they work; empty: all
  final List<String>? zones;

  const WorkerTasksDto({
    this.kinds,
    this.zones,
  });

  factory WorkerTasksDto.fromJson(Map<String, dynamic> json) => WorkerTasksDto(
        kinds: json['kinds'] == null ? null : (json['kinds'] as List<dynamic>).map((e) => e as String).toList(),
        zones: json['zones'] == null ? null : (json['zones'] as List<dynamic>).map((e) => e as String).toList(),
      );

  Map<String, dynamic> toJson() => {
        if (kinds != null) 'kinds': kinds,
        if (zones != null) 'zones': zones,
      };
}

/// A worker's own details (`PUT /api/workers/{id}`). Their name and email are the user account's.
class WorkerUpdateDto {
  /// 1 = morning, 2 = swing, 3 = overnight
  final int defaultShiftNumber;
  final int defaultWarehouseId;
  final String? phoneNumber;
  /// Comma-separated list of skills
  final String? skills;

  const WorkerUpdateDto({
    required this.defaultShiftNumber,
    required this.defaultWarehouseId,
    this.phoneNumber,
    this.skills,
  });

  factory WorkerUpdateDto.fromJson(Map<String, dynamic> json) => WorkerUpdateDto(
        defaultShiftNumber: (json['defaultShiftNumber'] as num).toInt(),
        defaultWarehouseId: (json['defaultWarehouseId'] as num).toInt(),
        phoneNumber: json['phoneNumber'] == null ? null : json['phoneNumber'] as String,
        skills: json['skills'] == null ? null : json['skills'] as String,
      );

  Map<String, dynamic> toJson() => {
        'defaultShiftNumber': defaultShiftNumber,
        'defaultWarehouseId': defaultWarehouseId,
        if (phoneNumber != null) 'phoneNumber': phoneNumber,
        if (skills != null) 'skills': skills,
      };
}

/// The yard at a warehouse: its spots, its docks with the trailer on each, and the trailers.
class Yard {
  final List<YardDock> docks;
  final List<YardSpot> spots;
  final List<YardTrailer> trailers;
  final int warehouseId;

  const Yard({
    required this.docks,
    required this.spots,
    required this.trailers,
    required this.warehouseId,
  });

  factory Yard.fromJson(Map<String, dynamic> json) => Yard(
        docks: (json['docks'] as List<dynamic>).map((e) => YardDock.fromJson(e as Map<String, dynamic>)).toList(),
        spots: (json['spots'] as List<dynamic>).map((e) => YardSpot.fromJson(e as Map<String, dynamic>)).toList(),
        trailers: (json['trailers'] as List<dynamic>).map((e) => YardTrailer.fromJson(e as Map<String, dynamic>)).toList(),
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'docks': docks.map((e) => e.toJson()).toList(),
        'spots': spots.map((e) => e.toJson()).toList(),
        'trailers': trailers.map((e) => e.toJson()).toList(),
        'warehouseId': warehouseId,
      };
}

/// A dock and the trailer at it.
class YardDock {
  /// INBOUND, OUTBOUND or BOTH
  final String direction;
  final int id;
  final int? mapHeight;
  final int? mapWidth;
  final int? mapX;
  final int? mapY;
  final String name;
  final String? scanCode;
  final int? trailerId;
  final String? trailerNumber;

  const YardDock({
    required this.direction,
    required this.id,
    this.mapHeight,
    this.mapWidth,
    this.mapX,
    this.mapY,
    required this.name,
    this.scanCode,
    this.trailerId,
    this.trailerNumber,
  });

  factory YardDock.fromJson(Map<String, dynamic> json) => YardDock(
        direction: json['direction'] as String,
        id: (json['id'] as num).toInt(),
        mapHeight: json['mapHeight'] == null ? null : (json['mapHeight'] as num).toInt(),
        mapWidth: json['mapWidth'] == null ? null : (json['mapWidth'] as num).toInt(),
        mapX: json['mapX'] == null ? null : (json['mapX'] as num).toInt(),
        mapY: json['mapY'] == null ? null : (json['mapY'] as num).toInt(),
        name: json['name'] as String,
        scanCode: json['scanCode'] == null ? null : json['scanCode'] as String,
        trailerId: json['trailerId'] == null ? null : (json['trailerId'] as num).toInt(),
        trailerNumber: json['trailerNumber'] == null ? null : json['trailerNumber'] as String,
      );

  Map<String, dynamic> toJson() => {
        'direction': direction,
        'id': id,
        if (mapHeight != null) 'mapHeight': mapHeight,
        if (mapWidth != null) 'mapWidth': mapWidth,
        if (mapX != null) 'mapX': mapX,
        if (mapY != null) 'mapY': mapY,
        'name': name,
        if (scanCode != null) 'scanCode': scanCode,
        if (trailerId != null) 'trailerId': trailerId,
        if (trailerNumber != null) 'trailerNumber': trailerNumber,
      };
}

/// A yard move to make: to a spot or a dock.
class YardMoveDto {
  final String? note;
  /// 1 (most urgent) to 5; default 3
  final int? priority;
  final int? toDockId;
  final int? toSpotId;
  final int trailerId;

  const YardMoveDto({
    this.note,
    this.priority,
    this.toDockId,
    this.toSpotId,
    required this.trailerId,
  });

  factory YardMoveDto.fromJson(Map<String, dynamic> json) => YardMoveDto(
        note: json['note'] == null ? null : json['note'] as String,
        priority: json['priority'] == null ? null : (json['priority'] as num).toInt(),
        toDockId: json['toDockId'] == null ? null : (json['toDockId'] as num).toInt(),
        toSpotId: json['toSpotId'] == null ? null : (json['toSpotId'] as num).toInt(),
        trailerId: (json['trailerId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        if (note != null) 'note': note,
        if (priority != null) 'priority': priority,
        if (toDockId != null) 'toDockId': toDockId,
        if (toSpotId != null) 'toSpotId': toSpotId,
        'trailerId': trailerId,
      };
}

/// A place in the yard, with the trailer on it.
class YardSpot {
  final int id;
  final int? mapHeight;
  final int? mapWidth;
  final int? mapX;
  final int? mapY;
  final String name;
  /// What the jockey scans (the name when not set)
  final String? scanCode;
  /// PARKING, STAGING or DROP
  final String spotType;
  final int? trailerId;
  final String? trailerNumber;
  final int warehouseId;

  const YardSpot({
    required this.id,
    this.mapHeight,
    this.mapWidth,
    this.mapX,
    this.mapY,
    required this.name,
    this.scanCode,
    required this.spotType,
    this.trailerId,
    this.trailerNumber,
    required this.warehouseId,
  });

  factory YardSpot.fromJson(Map<String, dynamic> json) => YardSpot(
        id: (json['id'] as num).toInt(),
        mapHeight: json['mapHeight'] == null ? null : (json['mapHeight'] as num).toInt(),
        mapWidth: json['mapWidth'] == null ? null : (json['mapWidth'] as num).toInt(),
        mapX: json['mapX'] == null ? null : (json['mapX'] as num).toInt(),
        mapY: json['mapY'] == null ? null : (json['mapY'] as num).toInt(),
        name: json['name'] as String,
        scanCode: json['scanCode'] == null ? null : json['scanCode'] as String,
        spotType: json['spotType'] as String,
        trailerId: json['trailerId'] == null ? null : (json['trailerId'] as num).toInt(),
        trailerNumber: json['trailerNumber'] == null ? null : json['trailerNumber'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'id': id,
        if (mapHeight != null) 'mapHeight': mapHeight,
        if (mapWidth != null) 'mapWidth': mapWidth,
        if (mapX != null) 'mapX': mapX,
        if (mapY != null) 'mapY': mapY,
        'name': name,
        if (scanCode != null) 'scanCode': scanCode,
        'spotType': spotType,
        if (trailerId != null) 'trailerId': trailerId,
        if (trailerNumber != null) 'trailerNumber': trailerNumber,
        'warehouseId': warehouseId,
      };
}

/// A new or changed yard spot.
class YardSpotDto {
  final int? mapHeight;
  final int? mapWidth;
  final int? mapX;
  final int? mapY;
  /// Up to 32 characters, unique in the warehouse
  final String name;
  final String? scanCode;
  /// PARKING (default), STAGING or DROP
  final String? spotType;

  const YardSpotDto({
    this.mapHeight,
    this.mapWidth,
    this.mapX,
    this.mapY,
    required this.name,
    this.scanCode,
    this.spotType,
  });

  factory YardSpotDto.fromJson(Map<String, dynamic> json) => YardSpotDto(
        mapHeight: json['mapHeight'] == null ? null : (json['mapHeight'] as num).toInt(),
        mapWidth: json['mapWidth'] == null ? null : (json['mapWidth'] as num).toInt(),
        mapX: json['mapX'] == null ? null : (json['mapX'] as num).toInt(),
        mapY: json['mapY'] == null ? null : (json['mapY'] as num).toInt(),
        name: json['name'] as String,
        scanCode: json['scanCode'] == null ? null : json['scanCode'] as String,
        spotType: json['spotType'] == null ? null : json['spotType'] as String,
      );

  Map<String, dynamic> toJson() => {
        if (mapHeight != null) 'mapHeight': mapHeight,
        if (mapWidth != null) 'mapWidth': mapWidth,
        if (mapX != null) 'mapX': mapX,
        if (mapY != null) 'mapY': mapY,
        'name': name,
        if (scanCode != null) 'scanCode': scanCode,
        if (spotType != null) 'spotType': spotType,
      };
}

/// A trailer on site (or one that has left), with where it is, its loads and its clocks.
class YardTrailer {
  final DateTime arrivedAt;
  final int? arrivedVisitId;
  final int? carrierCompanyId;
  final String? carrierName;
  final DateTime? departedAt;
  /// The visit that hooked it to take it away (set before it leaves)
  final int? departedVisitId;
  /// Minutes past the free time (0 within it)
  final int detentionMinutes;
  final int? dockId;
  final String? dockName;
  /// Minutes since it arrived (to its departure, once gone)
  final int dwellMinutes;
  /// The carrier's free time before detention
  final int freeHours;
  final int id;
  final List<TrailerLoad> loads;
  /// "Dock #1", "Spot S1", or "Not placed"
  final String location;
  /// The live yard move, if any
  final int? moveTaskId;
  /// Where the live yard move takes it
  final String? moveTo;
  final DateTime? movedAt;
  final String? note;
  final String? sealNumber;
  final String? spotName;
  /// EMPTY, LOADED or PARTIAL
  final String state;
  final String trailerNumber;
  final int warehouseId;
  final int? yardSpotId;

  const YardTrailer({
    required this.arrivedAt,
    this.arrivedVisitId,
    this.carrierCompanyId,
    this.carrierName,
    this.departedAt,
    this.departedVisitId,
    required this.detentionMinutes,
    this.dockId,
    this.dockName,
    required this.dwellMinutes,
    required this.freeHours,
    required this.id,
    required this.loads,
    required this.location,
    this.moveTaskId,
    this.moveTo,
    this.movedAt,
    this.note,
    this.sealNumber,
    this.spotName,
    required this.state,
    required this.trailerNumber,
    required this.warehouseId,
    this.yardSpotId,
  });

  factory YardTrailer.fromJson(Map<String, dynamic> json) => YardTrailer(
        arrivedAt: DateTime.parse(json['arrivedAt'] as String),
        arrivedVisitId: json['arrivedVisitId'] == null ? null : (json['arrivedVisitId'] as num).toInt(),
        carrierCompanyId: json['carrierCompanyId'] == null ? null : (json['carrierCompanyId'] as num).toInt(),
        carrierName: json['carrierName'] == null ? null : json['carrierName'] as String,
        departedAt: json['departedAt'] == null ? null : DateTime.parse(json['departedAt'] as String),
        departedVisitId: json['departedVisitId'] == null ? null : (json['departedVisitId'] as num).toInt(),
        detentionMinutes: (json['detentionMinutes'] as num).toInt(),
        dockId: json['dockId'] == null ? null : (json['dockId'] as num).toInt(),
        dockName: json['dockName'] == null ? null : json['dockName'] as String,
        dwellMinutes: (json['dwellMinutes'] as num).toInt(),
        freeHours: (json['freeHours'] as num).toInt(),
        id: (json['id'] as num).toInt(),
        loads: (json['loads'] as List<dynamic>).map((e) => TrailerLoad.fromJson(e as Map<String, dynamic>)).toList(),
        location: json['location'] as String,
        moveTaskId: json['moveTaskId'] == null ? null : (json['moveTaskId'] as num).toInt(),
        moveTo: json['moveTo'] == null ? null : json['moveTo'] as String,
        movedAt: json['movedAt'] == null ? null : DateTime.parse(json['movedAt'] as String),
        note: json['note'] == null ? null : json['note'] as String,
        sealNumber: json['sealNumber'] == null ? null : json['sealNumber'] as String,
        spotName: json['spotName'] == null ? null : json['spotName'] as String,
        state: json['state'] as String,
        trailerNumber: json['trailerNumber'] as String,
        warehouseId: (json['warehouseId'] as num).toInt(),
        yardSpotId: json['yardSpotId'] == null ? null : (json['yardSpotId'] as num).toInt(),
      );

  Map<String, dynamic> toJson() => {
        'arrivedAt': arrivedAt.toUtc().toIso8601String(),
        if (arrivedVisitId != null) 'arrivedVisitId': arrivedVisitId,
        if (carrierCompanyId != null) 'carrierCompanyId': carrierCompanyId,
        if (carrierName != null) 'carrierName': carrierName,
        if (departedAt != null) 'departedAt': departedAt?.toUtc().toIso8601String(),
        if (departedVisitId != null) 'departedVisitId': departedVisitId,
        'detentionMinutes': detentionMinutes,
        if (dockId != null) 'dockId': dockId,
        if (dockName != null) 'dockName': dockName,
        'dwellMinutes': dwellMinutes,
        'freeHours': freeHours,
        'id': id,
        'loads': loads.map((e) => e.toJson()).toList(),
        'location': location,
        if (moveTaskId != null) 'moveTaskId': moveTaskId,
        if (moveTo != null) 'moveTo': moveTo,
        if (movedAt != null) 'movedAt': movedAt?.toUtc().toIso8601String(),
        if (note != null) 'note': note,
        if (sealNumber != null) 'sealNumber': sealNumber,
        if (spotName != null) 'spotName': spotName,
        'state': state,
        'trailerNumber': trailerNumber,
        'warehouseId': warehouseId,
        if (yardSpotId != null) 'yardSpotId': yardSpotId,
      };
}
