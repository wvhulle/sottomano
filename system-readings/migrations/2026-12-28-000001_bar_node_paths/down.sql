DELETE FROM panel_pins;
DELETE FROM alert_watches;

INSERT INTO panel_pins (node_path)
VALUES ('{"Group":{"Agenda":"Notification"}}'), ('{"Group":{"Session":"Tray"}}');
