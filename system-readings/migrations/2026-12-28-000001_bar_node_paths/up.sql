DELETE FROM panel_pins;
DELETE FROM alert_watches;

INSERT INTO panel_pins (node_path)
VALUES ('{"Group":{"Top":{"Center":{"Agenda":"Notification"}}}}'), ('{"Group":{"Bottom":{"End":{"Session":"Tray"}}}}');
