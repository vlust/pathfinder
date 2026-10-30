/* Scoped presentation of authoritative engineering results, never a check engine. */
const PFValidation = (() => {
  const model = typeof PF !== "undefined" ? PF : require("./model.js");
  const states = {fail:"Recorded checks failed", insufficient:"Insufficient information",
    pass:"Recorded applicable checks passed", "not-applicable":"Recorded checks are not applicable",
    none:"No recorded coverage"};
  const rank = {fail:0, insufficient:1, pass:2, "not-applicable":3};
  const unresolved = finding => finding && ["fail","insufficient"].includes(finding.outcome);
  function snapshot(idx, scope) {
    const findings = model.findings(idx,scope);
    const diagnostics = idx ? idx.diagnostics.filter(one=>scope===idx.design.root ||
      model.subject(idx,one.at).owners.some(owner=>model.within(owner,scope))) : [];
    return {findings, verdict:model.verdict(findings), diagnostics};
  }
  function report(current, previous, scope) {
    const now=snapshot(current,scope), before=snapshot(previous,scope), rows=new Map();
    for (const [name,data,idx] of [["previous",before,previous],["current",now,current]]) for (const finding of data.findings) {
      if (!rows.has(finding.id)) rows.set(finding.id,{id:finding.id,current:null,previous:null});
      rows.get(finding.id)[name]={...finding, ...model.findingInfo(idx,finding)};
    }
    for (const row of rows.values()) {
      row.change = !previous ? "" : !row.previous ? "new" : !row.current ? "removed"
        : unresolved(row.previous) && !unresolved(row.current) ? "resolved"
        : model.stable(row.current) !== model.stable(row.previous) ? "changed" : "unchanged";
      row.finding = row.current || row.previous;
    }
    return {scope, current:now, previous:before, comparison:!!previous, rows:[...rows.values()]};
  }
  function visible(row, domains, outcome="all", changesOnly=false) {
    const finding=row.finding, active=model.domainSet(domains);
    return (!finding.domains.length || finding.domains.some(d=>active.has(d))) &&
      (outcome==="all" || finding.outcome===outcome) && (!changesOnly || row.change!=="unchanged");
  }
  function ordered(data, domains=model.DOMAINS, state={}, changesOnly=false) {
    const key=row=>state.sort==="check" ? row.finding.check : state.sort==="change" ? row.change : rank[row.finding.outcome];
    return data.rows.filter(row=>visible(row,domains,state.outcome,changesOnly)).sort((a,b)=>{
      const x=key(a),y=key(b), order=typeof x==="number" ? x-y : x.localeCompare(y);
      return (state.descending ? -order : order) || a.id.localeCompare(b.id);
    });
  }
  const counts = v => `${v.fail} failed · ${v.insufficient} insufficient · ${v.pass} passed · ${v["not-applicable"]} not applicable`;
  function countBadges(verdict) {
    const {el}=PFUI, group=el("p",undefined,"validation-counts");
    for (const [index,[outcome,label]] of [["fail","failed"],["insufficient","insufficient"],["pass","passed"],["not-applicable","not applicable"]].entries()) {
      if(index)group.append(" · ");
      group.appendChild(el("span",`${verdict[outcome]} ${label}`,`validation-count ${outcome}`));
    }
    group.setAttribute("aria-label",counts(verdict));
    return group;
  }
  const changeLabel = change => change === "removed" ? "No longer recorded" : change ? change[0].toUpperCase()+change.slice(1) : "";
  function exported(data, rows, freshness) {
    return JSON.stringify({scope:data.scope, freshness, current:data.current.verdict,
      previous:data.comparison ? data.previous.verdict : null,
      diagnostics:data.current.diagnostics, previous_diagnostics:data.previous.diagnostics,
      findings:rows.map(({id,current,previous,change})=>({id,current,previous,change}))},null,2)+"\n";
  }
  function card(ctx, finding, idx, snapshotName="current") {
    const {el,button,OUTCOMES}=PFUI, item=el("li",undefined,`finding ${finding.outcome}`);
    item.append(el("span",OUTCOMES[finding.outcome] || finding.outcome,"finding-outcome"),
      el("span",finding.message,"finding-message"));
    item.appendChild(el("p",`${finding.check}${snapshotName==="previous" ? " · Previous build" : ""}`,"hint"));
    const info=model.findingInfo(idx,finding), where=el("div",undefined,"finding-where");
    for (const ref of info.subjects) {
      const line=el("div",undefined,"finding-subject-line");
      const external=ref.owners.some(owner=>!model.within(owner,ctx.scope));
      line.appendChild(el("span",`${ref.scope ? ref.scope+" / " : ""}${ref.id}${external ? " · outside this scope" : ""}`));
      if (ref.resolved) {
        const locate=button("Locate",()=>ctx.locateSubject(ref,snapshotName));
        locate.dataset.locateSubject=ref.id; line.appendChild(locate);
        if (ref.kind==="instances") line.appendChild(button("Open",()=>ctx.locateSubject(ref,snapshotName,true)));
      } else line.appendChild(el("span"," · Reference unavailable in this snapshot","hint"));
      where.appendChild(line);
    }
    item.appendChild(where);
    const sources=[...new Set(info.coverage.map(path=>model.sourceOf(idx,path)).filter(Boolean))];
    if (sources.length) item.appendChild(el("p",`Source: ${sources.join(", ")}`,"hint"));
    return item;
  }
  function expansion(ctx,row,hidden=false) {
    const {el}=PFUI, panel=el("section",undefined,"validation-expansion");
    panel.setAttribute("aria-label",`Details for ${row.finding.check}`);
    if(hidden)panel.appendChild(el("p","This selected finding is hidden by the current filters.","hint"));
    if(!["ready","offline"].includes(ctx.freshness.state))
      panel.appendChild(el("p","Last good build results; current source results are unavailable.","finding-stale"));
    const list=el("ul",undefined,"record-list finding-list");
    if(row.current)list.appendChild(card(ctx,row.current,ctx.current));
    if(row.previous)list.appendChild(card(ctx,row.previous,row.previousIndex || ctx.old,"previous"));
    if(!row.current)panel.appendChild(el("p","No longer recorded in the current scope. This does not establish that the previous problem passed a check.","hint"));
    panel.appendChild(list);return panel;
  }
  function render(ctx,ticket) {
    const {$,el,button,OUTCOMES}=PFUI, host=$("report"), state=ctx.reportState();
    const focused=host.contains(document.activeElement) ? document.activeElement.dataset.reportFocus : null;
    const data=report(ctx.current,ctx.old,ctx.scope), rows=ordered(data,ctx.domains,state,ctx.changesOnly);
    host.replaceChildren(); host.setAttribute("aria-label",`Validation of ${ctx.scope}`);
    host.appendChild(el("h2","Validation"));
    const stale=!["ready","offline"].includes(ctx.freshness.state);
    const summary=el("div",undefined,"validation-summary"); summary.dataset.verdict=data.current.verdict.state;
    summary.setAttribute("role","status");
    summary.append(el("p",`${stale ? "Last good build: " : ""}${states[data.current.verdict.state]}`,"report-summary"),
      countBadges(data.current.verdict),el("p",`Full scope: ${ctx.scope}. Includes recorded engineering checks only.`,"hint"));
    if (data.comparison) summary.appendChild(el("p",`Previous scope: ${states[data.previous.verdict.state]} · ${counts(data.previous.verdict)}`,"hint"));
    host.appendChild(summary);
    // Drawing coverage is separate from recorded engineering check verdicts.
    const coverage = el("section", undefined, "layout-coverage");
    // It is reported only while a drawing reads layouts; with none read,
    // every placement would be missing and the list would say nothing.
    for (const instance of !ctx.layouts ? [] : ctx.current.design.instances.filter(one => (model.laidOut(ctx.current, one.path) || one.kind === "module") && model.within(one.path, ctx.scope))) {
      const capability = PFAssembly.capability({...ctx, snapshotFor: () => ctx.current}, instance.path);
      const missing = capability.unplaced || [], unrouted = capability.loom?.unrouted || [];
      const undeclared = capability.plan?.carriers.filter(carrier => carrier.ends.some(end => !end.access)) || [];
      if (!missing.length && !unrouted.length && !undeclared.length) continue;
      if (!coverage.children.length) coverage.appendChild(el("h3", "Layout coverage"));
      const item = el("div");
      item.appendChild(ctx.link("instances", instance.path));
      if (missing.length) item.appendChild(el("p", `No placement recorded for: ${missing.map(one => one.path).join(", ")}`));
      if (unrouted.length) item.appendChild(el("p", `No route section recorded for: ${unrouted.join(", ")}`));
      if (undeclared.length) item.appendChild(el("p", `No endpoint declared for a landing of: ${undeclared.map(carrier => carrier.id).join(", ")}`));
      coverage.appendChild(item);
    }
    if (coverage.children.length) host.appendChild(coverage);
    const controls=el("div",undefined,"report-controls");
    function select(labelText,field,options) {
      const label=el("label",labelText+" "), input=el("select"); input.dataset.reportFocus=field;input.setAttribute("aria-label",labelText);
      for (const [value,text] of options) {const option=el("option",text);option.value=value;input.appendChild(option);}
      input.value=state[field]; input.addEventListener("change",()=>ctx.updateReport({[field]:input.value}));
      label.appendChild(input);controls.appendChild(label);
    }
    select("Outcome","outcome",[["all","All outcomes"],...Object.entries(OUTCOMES)]);
    select("Sort","sort",[["outcome","Outcome"],["check","Rule"],["change","Change"]]);
    const direction=button(state.descending ? "Descending ↓" : "Ascending ↑",()=>ctx.updateReport({descending:!state.descending}),"report-action");
    direction.dataset.reportFocus="direction";controls.appendChild(direction);
    const download=button("Export JSON",()=>{
      const url=URL.createObjectURL(new Blob([exported(data,rows,ctx.freshness)],{type:"application/json"}));
      const link=el("a");link.href=url;link.download=ctx.scope.replaceAll("/","-")+"-validation.json";link.click();setTimeout(()=>URL.revokeObjectURL(url),1000);
    },"report-action"); download.dataset.reportFocus="export";controls.appendChild(download);
    controls.appendChild(button(`Return to ${ctx.lastDrawing==="assembly" ? "Assembly" : "Connectivity"}`,()=>ctx.setView(ctx.lastDrawing),"report-action"));
    host.appendChild(controls);
    const shown=new Set(rows.filter(row=>row.current).map(row=>row.id));
    const hidden=data.current.findings.filter(f=>unresolved(f)&&!shown.has(f.id));
    if (hidden.length) {
      const notice=el("p",`${hidden.length} failed or insufficient checks hidden by filters. `,"validation-hidden");
      const reveal=button("Reveal unresolved checks",()=>ctx.revealFindings(),"report-action");reveal.dataset.reportFocus="reveal";
      notice.appendChild(reveal);host.appendChild(notice);
    }
    host.appendChild(el("p",`${rows.length} of ${data.rows.length} finding rows shown. Full-scope verdict is unchanged by filters.`,"hint"));
    const expanded=data.rows.find(row=>row.id===state.expanded) || (state.expanded && state.retained ? {
      id:state.expanded,current:null,previous:state.retained.finding,finding:state.retained.finding,
      previousIndex:state.retained.index,change:"removed"
    } : null);
    if(expanded && !rows.some(row=>row.id===expanded.id))host.appendChild(expansion(ctx,expanded,true));
    for (const [name,items] of [["Source / graph diagnostics",data.current.diagnostics],["Previous source / graph diagnostics",data.previous.diagnostics]]) {
      if (!items.length) continue;
      const details=el("details");details.open=true; details.appendChild(el("summary",name));
      for(const diagnostic of items) details.appendChild(el("p",`${diagnostic.level}: ${diagnostic.at} — ${diagnostic.message}`));
      host.appendChild(details);
    }
    if (!rows.length) host.appendChild(el("p",data.rows.length ? "No findings match these filters." : "No engineering checks recorded in this scope.","report-empty"));
    const table=el("table",undefined,"bom-table validation-table"),head=el("thead"),header=el("tr");
    for(const name of ["Rule","Outcome","Affected objects / evidence",...(data.comparison?["Previous outcome","Change"]:[])]) {
      const th=el("th",name);th.scope="col";header.appendChild(th);
    }
    head.appendChild(header);table.appendChild(head);const body=el("tbody");
    for (const row of rows) {
      const tr=el("tr");tr.dataset.findingRow=row.id;tr.dataset.outcome=row.finding.outcome;
      const selected=state.expanded===row.id;
      if(selected) tr.classList.add("selected");
      const rule=el("td"), choose=button(row.finding.check,()=>ctx.selectFinding(row),"link");
      choose.dataset.reportFocus=row.id;choose.setAttribute("aria-expanded",String(selected));rule.appendChild(choose);
      tr.addEventListener("click",event=>{if(!event.target.closest("button"))ctx.selectFinding(row);});
      const details=el("td");details.append(el("div",row.finding.coverage.join(", ") || "Unresolved subject"),el("p",row.finding.message,"finding-message"));
      if(row.finding.coverage.some(owner=>!model.within(owner,ctx.scope)))details.appendChild(el("p","Includes hardware outside this scope.","hint"));
      const outcome=el("td");outcome.appendChild(el("span",row.current ? OUTCOMES[row.current.outcome] : "Not recorded",
        row.current ? `validation-outcome ${row.current.outcome}` : "validation-outcome unrecorded"));
      tr.append(rule,outcome,details);
      if(data.comparison)tr.append(el("td",row.previous ? OUTCOMES[row.previous.outcome] : "Not recorded"),el("td",changeLabel(row.change)));
      body.appendChild(tr);
      if(selected) {
        const detailRow=el("tr",undefined,"validation-detail-row"), detail=el("td");
        detail.colSpan=data.comparison ? 5 : 3;detail.appendChild(expansion(ctx,row));detailRow.appendChild(detail);body.appendChild(detailRow);
      }
    }
    table.appendChild(body);if(rows.length)host.appendChild(table);
    ctx.notice(ctx.changesOnly ? "Unchanged findings are hidden; full-scope verdicts remain visible." : "");ctx.empty("");ctx.status("");
    host.scrollTo(state.left,state.top);
    if(focused)host.querySelector(`[data-report-focus="${CSS.escape(focused)}"]`)?.focus({preventScroll:true});
    ctx.finish(ticket,{provider:"validation",availability:"ready",rows:String(rows.length)});
  }
  function inspect(ctx) {
    const {$,el}=PFUI, panel=$("detail"), selection=ctx.selected;
    $("preview").hidden=true;$("detail-title").textContent="Validation finding";panel.replaceChildren();
    const data=report(ctx.current,ctx.old,selection.scope),row=data.rows.find(one=>one.id===selection.id);
    if(!row){panel.appendChild(el("p","This finding is no longer recorded."));return;}
    if(!visible(row,ctx.domains,ctx.reportState(selection.scope,"validation").outcome,ctx.changesOnly))
      panel.appendChild(el("p","This selected finding is hidden by the current filters.","hint"));
    if(!["ready","offline"].includes(ctx.freshness.state))panel.appendChild(el("p","Last good build results; current source results are unavailable.","finding-stale"));
    const list=el("ul",undefined,"record-list finding-list");
    if(row.current)list.appendChild(card(ctx,row.current,ctx.current));
    if(row.previous)list.appendChild(card(ctx,row.previous,ctx.old,"previous"));
    if(!row.current)panel.appendChild(el("p","No longer recorded in the current scope. This does not establish that the previous problem passed a check.","hint"));
    panel.appendChild(list);
  }
  return {snapshot,report,ordered,visible,exported,states,card,render,inspect};
})();
if(typeof module!=="undefined")module.exports=PFValidation;
