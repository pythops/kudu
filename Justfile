default:
    @just --list


# Remove all kudu's folders
clean:
    rm -rf $XDG_RUNTIME_DIR/kudu
    rm -rf ~/.local/share/kudu
    sudo rm -rf /tmp/kudu_cloudinit
    sudo rm -rf /var/lib/kudu

# Run dnsmasq dhcp server
dnsmasq:
    sudo dnsmasq --conf-file=assets/dnsmasq/dnsmasq.conf --dhcp-leasefile=/tmp/kudu_leases --no-daemon

# Run VDE switch
vde:
    mkdir -p /tmp/kudu_vde/
    vde_switch -sock /tmp/kudu_vde/vde -M /tmp/kudu_vde/vde/mgt
