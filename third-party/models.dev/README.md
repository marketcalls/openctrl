# The services and models that openctrl knows by name

`models.tsv` is made from a public list of AI services, their models and their prices. It is not ours.

- **From:** <https://models.dev>, on the day that stands in the first line of `models.tsv`.
- **License:** MIT, see [LICENSE](LICENSE).
- **What is here:** of about 90 services, the models that can use tools and are not on their way out. Without tools, a model
  cannot work an app.
- **What is not here:** plans and coding passes, because their companies allow them only in certain programs. Services that a
  second, independent list does not know either. They still work in openctrl, by their address.

**`services.tsv` is ours.** It says which services are in, and where they are. Whoever uses a service sends a key there, and what
is on the screen. So a person adds each line, after reading the documentation of the service, and the public list cannot change an
address: the script stops if it names another one.

**Before every release,** run `scripts/new-models.sh`. It loads the list again and writes the newest models and prices. If it stops
at a service, look at its documentation, then change or remove the line in `services.tsv`.

openctrl never loads this list by itself. In the settings it asks the chosen service for its models, so a model that came out
after the release is there too, only without a price.
