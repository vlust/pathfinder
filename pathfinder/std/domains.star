"""What each domain calls its things, read from the one table, `domains.json`.

A port, a net and what builds a connection are the same records in every
domain. Electrical calls a port a pin and what builds a connection a
conductor; fluidic calls a net a line and what builds a connection a pipe. A
domain the table does not name says port and net. A type states its ports in
one group per domain, named by the domain's word for a port: `pins = {...}`
and `ports = {...}`. Every heading, report and error that names a domain's
thing asks here; a new domain is one more row of the table.
"""

_TABLE = domain_words()

def words(domain):
    """What a domain calls a port, a net and what builds a connection.

    Args:
      domain: a domain's name, `"electrical"`.

    Returns:
      A dict with `name`, `port`, `net` and `built`; `built` is None where the
      domain names nothing that builds a connection.

    Examples:

    ```python
    words("electrical")["port"]  # "pin"
    words("thermal")["port"]     # "port": a domain the table does not name
    ```
    """
    row = _TABLE.get(domain, {})
    return {
        "name": row.get("name", domain[:1].upper() + domain[1:]),
        "port": row.get("port", "port"),
        "net": row.get("net", "net"),
        "built": row.get("built"),
    }

"""Each domain's group of ports in a type, by the domain's plural word for a
port: `pins` for electrical, `ports` for fluidic.
"""
GROUPS = {words(domain)["port"] + "s": domain for domain in _TABLE}
