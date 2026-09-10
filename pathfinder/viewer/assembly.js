/* The Assembly view: which physical objects are here and how they connect.
 *
 * Assembly is a question, not a drawing. A harness answers it with its authored
 * loom, a cabinet will answer it with its placements, and a scope with nothing
 * recorded answers it by saying so. This module decides which representation
 * applies and hands the sheet to it; it never decides whether the question may
 * be asked, because a scope with no layout still has an assembly.
 */
const PFAssembly = (() => {
  const {localName} = PFUI;

  // What this scope can show physically, and what it cannot.
  // `unavailable` is a statement about the recorded data, never about the
  // reader's right to ask: the view stays selected and says what is missing.
  function capability(ctx, scope) {
    const loom = PF.loom(ctx.merged, scope);
    if (loom) return {provider: "loom", availability: "ready", label: "Loom layout", loom};
    return {provider: "none", availability: "unavailable", label: "No layout recorded",
      reason: `No physical layout has been authored for ${localName(scope)}, so where its hardware sits and which run of harness carries what is not recorded.`};
  }

  function render(ctx, ticket) {
    const chosen = capability(ctx, ctx.scope);
    if (chosen.provider === "loom") return PFLoom.render(ctx, ticket, chosen);
    // An absent layout is one fact about this scope, not a reason to send the
    // reader somewhere else: Connectivity is offered, never substituted.
    PFUI.$("canvas").replaceChildren();
    PFUI.$("canvas").setAttribute("aria-label", `Assembly of ${ctx.scope}`);
    ctx.empty(chosen.reason, [{label: "Open Connectivity", action: () => ctx.setView("connectivity")}]);
    ctx.notice([]);
    ctx.setLayout({width: 400, height: 250});
    ctx.status("");
    ctx.finish(ticket, {view: "assembly", provider: chosen.provider, availability: chosen.availability});
  }

  return {capability, render};
})();
if (typeof module !== "undefined") module.exports = PFAssembly;
