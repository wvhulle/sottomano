pub fn print(bus_name: &str) {
    print!(
        "[D-BUS Service]
Name={bus_name}
Exec=/bin/false
SystemdService=sottomano.service
"
    );
}
