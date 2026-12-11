# Mobile Models & API Endpoints

## Models

All models in `model.dart`. Use `fromJson` factory constructor for JSON deserialization.

```dart
factory WorkerInfo.fromJson(Map<String, dynamic> json) {
  return switch (json) {
    { 'workerId': int workerId, ... } => WorkerInfo(...),
    _ => throw const FormatException('Failed to parse WorkerInfo.'),
  };
}
```

Datetime strings from backend (e.g. `"2024-01-25T06:00:00Z"`) are parsed with `DateTime.parse()`.

## Mobile-Specific API Endpoints

All mobile backend routes are under `/api/mobile/`:

| Endpoint | Description |
|----------|-------------|
| `GET /api/mobile/worker` | Worker profile + clock status |
| `GET /api/mobile/worker/shifts?daysMax=7` | Upcoming shifts |
| `PUT /api/mobile/worker/timecard/{IN\|OUT}` | Clock in / clock out |
| `GET /api/mobile/worker/timecard?start_date=&end_date=` | Weekly timecard |

Do not use frontend API routes from the mobile app.
