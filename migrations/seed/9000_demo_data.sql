--
-- Demo/seed data (version 9000), kept apart from the schema migrations.
-- Applied at startup only when SEED_DEMO_DATA=true and the database has no users yet,
-- or by hand with: sqlx migrate run --source migrations/seed --ignore-missing
--
-- This file contains the example data that should be used only for 
-- development and testing. This file should not be used in a PRODUCTION
-- enviornment 
--
INSERT INTO users (id, username, email_address, first_name, last_name, role, password) VALUES
  (1, 'admin', 'admin@dev.null', 'Admin', 'Warehose', 'admin', '$argon2id$v=19$m=19456,t=2,p=1$Bg7Of0oEBrTHsOsivVWl3w$xi2Dg/B/4VBNrDModmxG4avdeKsg4RBN+st6sKbn0r4'),
  (2, 'jblack', 'jblack@dev.null', 'Jack', 'Black', 'user', '$argon2id$v=19$m=19456,t=2,p=1$Bg7Of0oEBrTHsOsivVWl3w$xi2Dg/B/4VBNrDModmxG4avdeKsg4RBN+st6sKbn0r4'),
  (3, 'tjones', 'tjones@dev.null', 'Ted', 'Jones', 'user', '$argon2id$v=19$m=19456,t=2,p=1$Bg7Of0oEBrTHsOsivVWl3w$xi2Dg/B/4VBNrDModmxG4avdeKsg4RBN+st6sKbn0r4'),
  (4, 'fsmith', 'fsmith@dev.null', 'Fred', 'Smith', 'user', '$argon2id$v=19$m=19456,t=2,p=1$Bg7Of0oEBrTHsOsivVWl3w$xi2Dg/B/4VBNrDModmxG4avdeKsg4RBN+st6sKbn0r4'),
  (5, 'snone', 'snone@dev.null', 'Sam', 'None', 'user', '$argon2id$v=19$m=19456,t=2,p=1$Bg7Of0oEBrTHsOsivVWl3w$xi2Dg/B/4VBNrDModmxG4avdeKsg4RBN+st6sKbn0r4'),
  (6, 'hware', 'hware@dev.null', 'Harold', 'Warehouse', 'user', '$argon2id$v=19$m=19456,t=2,p=1$Bg7Of0oEBrTHsOsivVWl3w$xi2Dg/B/4VBNrDModmxG4avdeKsg4RBN+st6sKbn0r4'),
  (7, 'thuman', 'thuman@dev.null', 'Tina', 'Human', 'user', '$argon2id$v=19$m=19456,t=2,p=1$Bg7Of0oEBrTHsOsivVWl3w$xi2Dg/B/4VBNrDModmxG4avdeKsg4RBN+st6sKbn0r4');

INSERT INTO workers (id, user_id, phone_number, address_id, default_shift_number, default_warehouse_id, skills) VALUES
  (1, 1, '555-555-3456', 1, 1, 1, 'forklift,pallet jack'),
  (2, 2, '555-555-4567', 1, 1, 1, 'forklift,pallet jack'),
  (3, 3, '555-555-5678', 1, 1, 1, 'forklift,pallet jack'),
  (4, 4, '555-555-6789', 1, 1, 1, 'forklift,pallet jack'),
  (5, 5, '555-555-7890', 1, 1, 1, 'forklift,pallet jack');

INSERT INTO addresses (street1, street2, city, state, region, country, postal_code, latitude, longitude, contact_name, contact_phone, contact_email, contact_fax, contact_url) VALUES 
	('123 Main St', NULL, 'Fresno', 'CA', NULL, 'USA', '93727', NULL, NULL, 'Fred Wilson', '559-123-4567', 'fwilson@acme.com', NULL, NULL),
	('456 T St', NULL, 'Bakesfield', 'CA', NULL, 'USA', '93727', NULL, NULL, 'Ted Wilson', '789-123-4567', 'twilson@acme.com', NULL, NULL),
	('789 Produce Dr', NULL, 'San Jose', 'CA', NULL, 'USA', '95880', NULL, NULL, 'Steve Wilson', '650-123-4567', 'swilson@acme.com', NULL, NULL);

INSERT INTO warehouses (id, name, address_id) VALUES 
  (1,'Fresno', 1), 
  (2,'Bakersfield', 2), 
  (3,'San Jose', 3);

INSERT INTO docks (id, name, warehouse_id) VALUES 
  (1,'#1', 1), 
  (2,'#2', 1), 
  (3,'#3', 1), 
  (4,'Door', 1), 
  (5,'#1', 2), 
  (6,'#2', 2), 
  (7,'#3', 2),
  (8,'#1', 3),
  (9,'#2', 3),
  (10,'East Side', 3);

INSERT INTO exceptions (status, warehouse_id, level, code, message) VALUES
  ('NEW', 1, 1, 9, 'Load [123-4567] has no aviable dock to deliver to on 2023-01-12 14:45'),
  ('NEW', 1, 1, 9, 'Item requires temperature range [0°F-30°F] but no avilable locations...'),
  ('NEW', 2, 1, 9, 'Load [123-4567] has no aviable dock to deliver to'),
  ('NEW', 2, 1, 9, 'Load [123-4567] has no aviable dock to deliver to'),
  ('NEW', 3, 1, 9, 'Warehouse transfer of load [123-4567] from [San Jose] to [Fresno] requires...');
  
INSERT INTO loads (load_type, status, warehouse_id, customer_address_id, dock_id, reference_number, expected_delivery) VALUES
  ('SHIPPING' , 'TRANSIT', 1, 0, 1, 'BIGLOAD#1', '2023-12-25 12:00:00'),
  ('SHIPPING' , 'TRANSIT', 1, 0, 2, 'BIGLOAD#2', '2023-12-25 12:00:00'),
  ('SHIPPING' , 'LOADING', 1, 0, 3, 'BIGLOAD#3', '2023-12-25 12:00:00'),
  ('SHIPPING' , 'TRANSIT', 1, 0, 4, 'BIGLOAD#4', '2023-12-25 12:00:00'),
  ('RECEIVING', 'TRANSIT', 1, 0, 1, 'OUT GOING#1', '2023-12-25 12:00:00'),
  ('RECEIVING' , 'TRANSIT', 1, 0,2, 'OUT GOING#1', '2023-12-25 12:00:00'),
  ('RECEIVING' , 'UNLOADING', 1, 0, 3, 'OUT GOING#1', '2023-12-25 12:00:00'),
  ('RECEIVING' , 'DOCK', 1, 0, 4, 'OUT GOING#1', '2023-12-25 12:00:00');

INSERT INTO pallets (id, scan_code,warehouse_id,load_id) VALUES
  (1,'123123-132123',1,1),(2,'123123-132124',1,1),(3,'123123-132125',1,1),(4,'123123-132126',1,1), (5,'123125-132126',1,1);

INSERT INTO load_pallets (load_id, pallet_id) VALUES
  (1,1), (2,2), (3,3), (3,4), (1,5);

INSERT INTO items (id,prefered_warehouse_id,sku,name,default_uom) VALUES
  (1,1,'1000-1000-01','Strawberries 10lb','Case'),
  (2,1,'1000-1000-02','Strawberries Lrg','Case'),
  (3,1,'1000-1000-03','Strawberries Small','Case'),
  (4,1,'1000-1002-01','Blueberries','Case');

INSERT INTO lots (warehouse_id,sku,item_best_by_date,item_qty,pallet_id) VALUES
  (1,'1000-1000-01','2023-12-25 00:00:00',100,1),
  (1,'1000-1000-02','2023-12-27 00:00:00',100,2),
  (1,'1000-1000-03','2024-01-02 00:00:00',100,3),
  (1,'1000-1002-01','2023-01-30 00:00:00',100,4);

INSERT INTO timeclock (id, user_id, clock_in, clock_out) VALUES
	(1,3,'2024-02-05 12:00:00', '2024-02-05 16:00:00'),
	(2,3,'2024-02-05 16:30:00', '2024-02-05 22:30:00'),
	(3,3,'2024-02-06 12:00:00', '2024-02-06 16:00:00'),
	(4,3,'2024-02-06 16:30:00', '2024-02-06 20:30:00'),
	(5,3,'2024-02-07 12:00:00', '2024-02-07 16:00:00'),
	(6,3,'2024-02-07 16:30:00', '2024-02-07 21:30:00'),
	(7,3,'2024-02-08 12:00:00', '2024-02-08 16:00:00'),
	(8,3,'2024-02-08 16:30:00', '2024-02-08 20:30:00'),
	(9,3,'2024-02-09 12:00:00', '2024-02-09 16:00:00'),
	(10,3,'2024-02-09 16:30:00', '2024-02-09 20:30:00'),
	(11,5,'2024-02-05 12:00:00', '2024-02-05 16:00:00'),
	(12,5,'2024-02-05 16:30:00', '2024-02-05 20:30:00'),
	(13,5,'2024-02-06 12:00:00', '2024-02-06 16:00:00'),
	(14,5,'2024-02-06 16:30:00', '2024-02-06 20:30:00'),
	(15,5,'2024-02-07 12:00:00', '2024-02-07 16:00:00'),
	(16,5,'2024-02-07 16:30:00', '2024-02-07 20:30:00'),
	(17,5,'2024-02-08 12:00:00', '2024-02-08 16:00:00'),
	(18,5,'2024-02-08 16:30:00', '2024-02-08 20:30:00'),
	(19,5,'2024-02-09 12:00:00', '2024-02-09 16:00:00'),
	(20,5,'2024-02-09 16:30:00', '2024-02-09 20:30:00');


--  VARCHAR(16),   -- SHELF, BIN, PALLET, RACK, FLOOR
INSERT INTO storage_space (id, name, storage_region, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth, temperture) VALUES
  (1, 'Fresh Veggies', 'Produce', 'SHELF', '123-123-123', 1, 48.0, 48.0, 48.0, '32°F-40°F'),
  (2, 'Frozen Veggies', 'Produce', 'SHELF', '123-123-124', 1, 48.0, 48.0, 48.0, '0°F-32°F'),
  (3, 'Dry Goods', 'Produce', 'SHELF', '123-123-125', 1, 48.0, 48.0, 48.0, '60°F-80°F'),
  (4, 'Fresh Veggies', 'Produce', 'SHELF', '123-123-126', 2, 48.0, 48.0, 48.0, '32°F-40°F'),
  (5, 'Frozen Veggies', 'Produce', 'SHELF', '123-123-127', 2, 48.0, 48.0, 48.0, '0°F-32°F'),
  (6, 'Dry Goods', 'Produce', 'SHELF', '123-123-128', 2, 48.0, 48.0, 48.0, '60°F-80°F'),
  (7, 'Fresh Veggies', 'Produce', 'SHELF', '123-123-129', 3, 48.0, 48.0, 48.0, '32°F-40°F'),
  (8, 'Frozen Veggies', 'Produce', 'SHELF', '123-123-130', 3, 48.0, 48.0, 48.0, '0°F-32°F'),
  (9, 'Dry Goods', 'Produce', 'SHELF', '123-123-131', 3, 48.0, 48.0, 48.0, '60°F-80°F');
