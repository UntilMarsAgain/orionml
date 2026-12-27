/* OrionML default browser behavior.
 *
 * Covers variant groups, deferred variant CSS/JS assets, theme following,
 * collapsible navboxes, numbered/highlighted code blocks, and optional
 * integrations with window.mermaid, window.katex, window.hljs and
 * window.lucide.
 *
 * The script is designed to be safe to run more than once and to run before
 * or after DOMContentLoaded.
 */
(function () {
  "use strict";

  var PAGE_MARK = "data-orionml-page-bound";
  var THEME_ATTR = "data-orionml-theme";
  var THEME_KEY = "orionml-theme";
  var THEME_TOGGLE_BOUND = "data-orionml-theme-toggle-bound";
  var MOUNTED = "data-orionml-mounted";
  var GROUP_BOUND = "data-orionml-group-bound";
  var NAVBOX_BOUND = "data-orionml-navbox-bound";
  var CODE_BOUND = "data-orionml-code-bound";
  var CODE_LINK_BOUND = "data-orionml-code-link-bound";

  var self = typeof document !== "undefined" ? document.currentScript : null;

  function asText(value) {
    return value === null || typeof value === "undefined" ? "" : String(value);
  }

  function readEnvMetadata() {
    if (typeof document === "undefined") {
      return {};
    }
    var node = document.getElementById("orionml-env");
    if (!node) {
      return {};
    }
    try {
      return JSON.parse(node.textContent || "{}") || {};
    } catch (error) {
      return {};
    }
  }

  function normalizeTime(value) {
    value = value || {};
    var datetime = value.datetime || {};
    var date = value.date || {};
    var time = value.time || {};
    return {
      datetime: { utc: asText(datetime.utc), local: asText(datetime.local) },
      date: { utc: asText(date.utc), local: asText(date.local) },
      time: { utc: asText(time.utc), local: asText(time.local) },
      timestamp: asText(value.timestamp),
      timestampMs: asText(value.timestampMs)
    };
  }

  function addTimeFields(target, value) {
    var time = normalizeTime(value);
    target.datetime = time.datetime;
    target.date = time.date;
    target.time = time.time;
    target.timestamp = time.timestamp;
    target.timestampMs = time.timestampMs;
    return target;
  }

  function normalizeTimezone(value) {
    value = value || {};
    return { name: asText(value.name), offset: asText(value.offset) };
  }

  function normalizeEnvMetadata(meta) {
    meta = meta || {};
    var orionml = meta.orionml || {};
    var versionParts = orionml.versionParts || {};
    var rust = orionml.rust || {};
    var build = meta.build || {};
    var platform = meta.platform || {};

    var normalized = {
      orionml: {
        name: asText(orionml.name),
        version: asText(orionml.version),
        versionParts: {
          major: asText(versionParts.major),
          minor: asText(versionParts.minor),
          patch: asText(versionParts.patch),
          pre: asText(versionParts.pre)
        },
        profile: asText(orionml.profile),
        rust: { version: asText(rust.version), channel: asText(rust.channel) },
        compiled: normalizeTime(orionml.compiled),
        commit: asText(orionml.commit),
        commitShort: asText(orionml.commitShort),
        dirty: asText(orionml.dirty)
      },
      build: addTimeFields({}, build),
      platform: {
        os: asText(platform.os),
        family: asText(platform.family),
        arch: asText(platform.arch),
        target: asText(platform.target),
        pointerWidth: asText(platform.pointerWidth),
        endian: asText(platform.endian),
        exeSuffix: asText(platform.exeSuffix)
      }
    };
    normalized.build.timezone = normalizeTimezone(build.timezone);
    normalized.build.mode = asText(build.mode);
    normalized.build.encoding = asText(build.encoding);
    return normalized;
  }

  function pad2(value) {
    return value < 10 ? "0" + value : String(value);
  }

  function timezoneOffset(date) {
    var minutes = -date.getTimezoneOffset();
    var sign = minutes >= 0 ? "+" : "-";
    var abs = Math.abs(minutes);
    return sign + pad2(Math.floor(abs / 60)) + ":" + pad2(abs % 60);
  }

  function browserTimezoneName() {
    try {
      if (typeof Intl !== "undefined" && Intl.DateTimeFormat) {
        var name = Intl.DateTimeFormat().resolvedOptions().timeZone;
        if (name) {
          return name;
        }
      }
    } catch (error) {
      return "";
    }
    return "";
  }

  function dateTimeParts(date, utc) {
    var year = utc ? date.getUTCFullYear() : date.getFullYear();
    var month = (utc ? date.getUTCMonth() : date.getMonth()) + 1;
    var day = utc ? date.getUTCDate() : date.getDate();
    var hours = utc ? date.getUTCHours() : date.getHours();
    var minutes = utc ? date.getUTCMinutes() : date.getMinutes();
    var seconds = utc ? date.getUTCSeconds() : date.getSeconds();
    return {
      date: year + "-" + pad2(month) + "-" + pad2(day),
      time: pad2(hours) + ":" + pad2(minutes) + ":" + pad2(seconds)
    };
  }

  function browserNow(asNumbers) {
    var date = new Date();
    var utc = dateTimeParts(date, true);
    var local = dateTimeParts(date, false);
    var offset = timezoneOffset(date);
    var timestamp = Math.floor(date.getTime() / 1000);
    var timestampMs = date.getTime();
    return {
      datetime: {
        utc: utc.date + "T" + utc.time + "Z",
        local: local.date + "T" + local.time + offset
      },
      date: { utc: utc.date, local: local.date },
      time: { utc: utc.time, local: local.time },
      timestamp: asNumbers ? timestamp : String(timestamp),
      timestampMs: asNumbers ? timestampMs : String(timestampMs),
      timezone: { name: browserTimezoneName(), offset: offset }
    };
  }

  function currentNow() {
    return browserNow(true);
  }

  function runtimeMode() {
    var mode = self && self.getAttribute("data-orionml-mode");
    if (mode) {
      return mode;
    }
    if (self && self.src) {
      return "linked";
    }
    return self ? "inline" : "";
  }

  function runtimeEnvironment() {
    var now = browserNow(false);
    var nav = typeof navigator !== "undefined" ? navigator : {};
    var languages = nav.languages ? Array.prototype.slice.call(nav.languages) : [];
    var platform = (nav.userAgentData && nav.userAgentData.platform) || nav.platform || "";
    return {
      initialized: {
        datetime: now.datetime,
        date: now.date,
        time: now.time,
        timestamp: now.timestamp,
        timestampMs: now.timestampMs
      },
      timezone: now.timezone,
      locale: asText(nav.language),
      languages: languages.map(asText),
      platform: asText(platform),
      userAgent: asText(nav.userAgent),
      mode: runtimeMode()
    };
  }

  function buildEnv() {
    var env = normalizeEnvMetadata(readEnvMetadata());
    env.runtime = runtimeEnvironment();
    return env;
  }

  var ENV = buildEnv();

  var groupEls = Object.create(null);
  var active = Object.create(null);
  var runs = Object.create(null);
  var listeners = [];

  function currentTheme() {
    var html = document.documentElement;
    var attr = html.getAttribute(THEME_ATTR);
    if (attr === "light" || attr === "dark") {
      return attr;
    }
    return window.matchMedia &&
      window.matchMedia("(prefers-color-scheme: dark)").matches
      ? "dark"
      : "light";
  }

  function groupId(group) {
    return group.getAttribute("data-orionml-group") || "";
  }

  function groupOf(el) {
    if (!el || !el.closest) {
      return null;
    }
    return el.closest("[data-orionml-group]");
  }

  function ownElements(group, attribute) {
    var out = [];
    group.querySelectorAll("[" + attribute + "]").forEach(function (el) {
      if (groupOf(el) === group) {
        out.push(el);
      }
    });
    return out;
  }

  function optionValue(el) {
    return el.getAttribute("data-orionml-option") || "";
  }

  function panelValue(el) {
    return el.getAttribute("data-orionml-panel") || "";
  }

  function emitEvent(name, detail) {
    document.dispatchEvent(new CustomEvent(name, { detail: detail }));
  }

  function emitChange(group, value, previous) {
    var detail = { group: group, value: value, previous: previous };
    emitEvent("orionml:variantchange", detail);
    listeners.forEach(function (listener) {
      listener(detail);
    });
  }

  function emitAsset(kind, asset, run, mounted) {
    emitEvent(kind, {
      group: asset.getAttribute("data-orionml-group") || "",
      value: asset.getAttribute("data-orionml-value") || "",
      key: asset.getAttribute("data-orionml-key") || "",
      run: run,
      mounted: mounted
    });
  }

  function setGroupState(group, value, silent) {
    var id = groupId(group);
    var previous = active[id];
    active[id] = value;
    var onClass = group.getAttribute("data-orionml-on-class") || "";

    ownElements(group, "data-orionml-option").forEach(function (el) {
      var on = optionValue(el) === value;
      if (el.getAttribute("role") === "tab") {
        el.setAttribute("aria-selected", on ? "true" : "false");
      }
      if (onClass) {
        el.classList.toggle(onClass, on);
      } else if (el.classList.contains("orionml-tabs__tab")) {
        el.classList.toggle("orionml-tabs__tab--on", on);
      }
    });

    ownElements(group, "data-orionml-panel").forEach(function (el) {
      if (panelValue(el) === value) {
        el.removeAttribute("hidden");
      } else {
        el.setAttribute("hidden", "hidden");
      }
    });

    if (!silent && previous !== value) {
      emitChange(id, value, previous);
    }
  }

  function resolveInitial(group) {
    var control = group.getAttribute("data-orionml-control") || "manual";
    if (control === "theme") {
      return currentTheme();
    }
    var declared = group.getAttribute("data-orionml-default");
    if (declared !== null) {
      return declared;
    }
    var first = ownElements(group, "data-orionml-option")[0];
    return first ? optionValue(first) : "";
  }

  function scanGroups(root) {
    root.querySelectorAll("[data-orionml-group]").forEach(function (group) {
      var id = groupId(group);
      if (!id) {
        return;
      }
      groupEls[id] = group;
      if (!(id in active)) {
        active[id] = resolveInitial(group);
      }
      setGroupState(group, active[id], true);

      if (group.getAttribute("data-orionml-control") === "theme" || group.hasAttribute(GROUP_BOUND)) {
        return;
      }
      group.setAttribute(GROUP_BOUND, "");
      ownElements(group, "data-orionml-option").forEach(function (el) {
        el.addEventListener("click", function () {
          setGroupState(group, optionValue(el), false);
          refreshAssets();
        });
      });
    });
  }

  // ---- deferred assets -------------------------------------------------

  function ancestorPanelsActive(asset) {
    var node = asset.parentElement;
    while (node) {
      if (node.hasAttribute && node.hasAttribute("data-orionml-panel")) {
        var group = groupOf(node);
        if (!group || active[groupId(group)] !== panelValue(node)) {
          return false;
        }
      }
      node = node.parentElement;
    }
    return true;
  }

  function assetActive(asset) {
    var id = asset.getAttribute("data-orionml-group") || "";
    var value = asset.getAttribute("data-orionml-value") || "";
    if (id) {
      if (!groupEls[id]) {
        return false;
      }
      if (value !== "*" && active[id] !== value) {
        return false;
      }
    }
    return ancestorPanelsActive(asset);
  }

  function assetContent(asset) {
    if (asset.content && typeof asset.content.textContent === "string") {
      return asset.content.textContent;
    }
    return asset.textContent || "";
  }

  function copyEnv(node, asset) {
    ["data-orionml-version", "data-orionml-group", "data-orionml-value", "data-orionml-key", "data-orionml-runtime-kind"].forEach(function (name) {
      var value = asset.getAttribute(name);
      if (value !== null) {
        node.setAttribute(name, value);
      }
    });
    node.setAttribute(MOUNTED, "");
  }

  function runRecord(key) {
    if (!runs[key]) {
      runs[key] = { count: 0, done: false };
    }
    return runs[key];
  }

  function hasRun(key) {
    return !!key && !!runs[key] && runs[key].done;
  }

  function runCount(key) {
    return key && runs[key] ? runs[key].count : 0;
  }

  function markRun(key) {
    if (key) {
      runRecord(key).done = true;
    }
  }

  function bumpRun(key) {
    var record = runRecord(key);
    record.count += 1;
    return record.count;
  }

  function mountAsset(asset) {
    var kind = asset.getAttribute("data-orionml-asset");
    if (kind !== "css" && kind !== "js") {
      return;
    }
    var href = asset.getAttribute("data-orionml-href");
    var key = asset.getAttribute("data-orionml-key") || "";
    var once = asset.hasAttribute("data-orionml-once");
    if (kind === "js" && once && hasRun(key)) {
      return;
    }

    var node;
    var run = 0;
    if (kind === "css") {
      if (href) {
        node = document.createElement("link");
        node.rel = "stylesheet";
        node.href = href;
        node.setAttribute("data-orionml-mode", "linked");
      } else {
        node = document.createElement("style");
        node.textContent = assetContent(asset);
        node.setAttribute("data-orionml-mode", "inline");
      }
      document.head.appendChild(node);
    } else {
      node = document.createElement("script");
      node.async = false;
      if (href) {
        node.src = href;
        node.setAttribute("data-orionml-mode", "linked");
      } else {
        node.textContent = assetContent(asset);
        node.setAttribute("data-orionml-mode", "inline");
      }
      run = bumpRun(key);
      node.setAttribute("data-orionml-run", String(run));
      copyEnv(node, asset);
      asset.__orionmlMounted = node;
      if (href) {
        node.addEventListener("load", function () {
          markRun(key);
        });
        document.head.appendChild(node);
      } else {
        document.head.appendChild(node);
        markRun(key);
      }
      emitAsset("orionml:variantmount", asset, run, node);
      return;
    }

    copyEnv(node, asset);
    asset.__orionmlMounted = node;
    emitAsset("orionml:variantmount", asset, run, node);
  }

  function unmountAsset(asset) {
    var node = asset.__orionmlMounted;
    if (node && node.parentNode) {
      node.parentNode.removeChild(node);
    }
    asset.__orionmlMounted = null;
    emitAsset("orionml:variantunmount", asset, 0, node || null);
  }

  function refreshAssets() {
    document.querySelectorAll("[data-orionml-asset]").forEach(function (asset) {
      var shouldMount = assetActive(asset);
      var mounted = asset.__orionmlMounted;
      if (shouldMount && !mounted) {
        mountAsset(asset);
      } else if (!shouldMount && mounted) {
        unmountAsset(asset);
      }
    });
  }

  // ---- theme -----------------------------------------------------------

  function refreshTheme() {
    var value = currentTheme();
    document.querySelectorAll('[data-orionml-group][data-orionml-control="theme"]').forEach(function (group) {
      var id = groupId(group);
      var previous = active[id];
      active[id] = value;
      setGroupState(group, value, true);
      if (previous !== value) {
        emitChange(id, value, previous);
      }
    });
    refreshAssets();
  }

  function storedTheme() {
    try {
      var value = window.localStorage.getItem(THEME_KEY);
      return value === "light" || value === "dark" ? value : null;
    } catch (err) {
      return null;
    }
  }

  function applyStoredTheme() {
    if (!document.querySelector("[data-orionml-theme-toggle]")) {
      return;
    }
    var value = storedTheme();
    if (value) {
      document.documentElement.setAttribute(THEME_ATTR, value);
    }
  }

  function bindThemeToggles() {
    document.querySelectorAll("[data-orionml-theme-toggle]").forEach(function (button) {
      if (button.hasAttribute(THEME_TOGGLE_BOUND)) {
        return;
      }
      button.setAttribute(THEME_TOGGLE_BOUND, "");
      button.addEventListener("click", function () {
        var next = currentTheme() === "dark" ? "light" : "dark";
        document.documentElement.setAttribute(THEME_ATTR, next);
        try {
          window.localStorage.setItem(THEME_KEY, next);
        } catch (err) {
          // Ignore storage errors in private mode.
        }
        refreshTheme();
      });
    });
  }

  function bindThemeWatchers() {
    var html = document.documentElement;
    if (window.MutationObserver) {
      var observer = new MutationObserver(function (mutations) {
        for (var i = 0; i < mutations.length; i += 1) {
          if (mutations[i].type === "attributes") {
            refreshTheme();
            break;
          }
        }
      });
      observer.observe(html, { attributes: true, attributeFilter: [THEME_ATTR] });
    }
    var media = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)");
    if (media && media.addEventListener) {
      media.addEventListener("change", function () {
        var pinned = html.getAttribute(THEME_ATTR);
        if (pinned !== "light" && pinned !== "dark") {
          refreshTheme();
        }
      });
    }
  }

  // ---- navbox ----------------------------------------------------------

  function initNavbox(navbox) {
    if (navbox.hasAttribute(NAVBOX_BOUND)) {
      return;
    }
    var toggle = navbox.querySelector(":scope > .orionml-navbox__bar > .orionml-navbox__toggle");
    if (!toggle) {
      return;
    }
    navbox.setAttribute(NAVBOX_BOUND, "");
    var body = navbox.querySelector(":scope > .orionml-navbox__body");

    function apply(collapsed) {
      navbox.dataset.orionmlState = collapsed ? "collapsed" : "expanded";
      toggle.setAttribute("aria-expanded", collapsed ? "false" : "true");
      var show = toggle.dataset.orionmlLabelShow || "Show";
      var hide = toggle.dataset.orionmlLabelHide || "Hide";
      toggle.textContent = collapsed ? show : hide;
      if (body) {
        if (collapsed) {
          body.setAttribute("hidden", "hidden");
        } else {
          body.removeAttribute("hidden");
        }
      }
    }

    toggle.addEventListener("click", function () {
      apply(navbox.dataset.orionmlState !== "collapsed");
    });
    apply(navbox.dataset.orionmlState === "collapsed");
  }

  // ---- code blocks and optional external renderers ---------------------

  function splitCodeLines(code) {
    var fragment = document.createDocumentFragment();
    var line = document.createElement("span");
    line.className = "orionml-code__line";
    var stack = [];
    var holder = line;

    function newLine() {
      fragment.appendChild(line);
      line = document.createElement("span");
      line.className = "orionml-code__line";
      holder = line;
      for (var i = 0; i < stack.length; i += 1) {
        var clone = stack[i].template.cloneNode(false);
        holder.appendChild(clone);
        holder = clone;
        stack[i].clone = clone;
      }
    }

    function appendText(text) {
      var parts = text.split(/\r\n|\n|\r/);
      for (var i = 0; i < parts.length; i += 1) {
        if (parts[i]) {
          holder.appendChild(document.createTextNode(parts[i]));
        }
        if (i < parts.length - 1) {
          newLine();
        }
      }
    }

    function walk(node) {
      if (node.nodeType === 3) {
        appendText(node.nodeValue || "");
        return;
      }
      if (node.nodeType !== 1) {
        return;
      }
      var clone = node.cloneNode(false);
      holder.appendChild(clone);
      stack.push({ template: node, clone: clone });
      holder = clone;
      for (var child = node.firstChild; child; child = child.nextSibling) {
        walk(child);
      }
      stack.pop();
      holder = stack.length ? stack[stack.length - 1].clone : line;
    }

    for (var child = code.firstChild; child; child = child.nextSibling) {
      walk(child);
    }
    fragment.appendChild(line);
    code.textContent = "";
    code.appendChild(fragment);
  }

  function applyCodeHighlights(pre, code) {
    var spec = pre.getAttribute("data-orionml-highlight");
    var start = parseInt(pre.getAttribute("data-orionml-line-start") || "1", 10);
    if (!spec || !(start > 0)) {
      return;
    }
    var lines = code.querySelectorAll(".orionml-code__line");
    spec.split(",").forEach(function (piece) {
      var bounds = piece.trim().split("-");
      var from = parseInt(bounds[0], 10);
      var to = bounds.length > 1 ? parseInt(bounds[1], 10) : from;
      if (!(from > 0) || !(to >= from)) {
        return;
      }
      for (var number = from; number <= to; number += 1) {
        var index = number - start;
        if (index >= 0 && index < lines.length) {
          lines[index].classList.add("orionml-code__line--highlight");
        }
      }
    });
  }

  function bindCodeBlocks(root) {
    root.querySelectorAll("pre.orionml-template-code").forEach(function (pre) {
      if (pre.hasAttribute(CODE_BOUND)) {
        return;
      }
      var linesOn = pre.getAttribute("data-orionml-lines") === "on";
      var highlight = pre.getAttribute("data-orionml-highlight");
      if (!linesOn && !highlight) {
        return;
      }
      var code = pre.querySelector(":scope > code");
      if (!code) {
        return;
      }
      var start = parseInt(pre.getAttribute("data-orionml-line-start") || "1", 10);
      if (!(start > 0)) {
        start = 1;
      }
      splitCodeLines(code);
      code.style.setProperty("--orionml-line-start", String(start - 1));
      var lineCount = code.querySelectorAll(".orionml-code__line").length;
      var lastNumber = start + Math.max(lineCount, 1) - 1;
      pre.style.setProperty("--orionml-code-line-width", String(lastNumber).length + "ch");
      if (highlight) {
        applyCodeHighlights(pre, code);
      }
      pre.setAttribute(CODE_BOUND, "");
    });
  }

  // Links inside a code summary must not toggle the details element.
  function bindCodeSummaryLinks(root) {
    root.querySelectorAll(".orionml-code__summary a").forEach(function (link) {
      if (link.hasAttribute(CODE_LINK_BOUND)) {
        return;
      }
      link.addEventListener("click", function (event) {
        event.stopPropagation();
      });
      link.setAttribute(CODE_LINK_BOUND, "");
    });
  }

  function updateRuntimeTime(el) {
    var value = currentNow();
    var zone = el.getAttribute("data-orionml-now") === "utc" ? "utc" : "local";
    var format = el.getAttribute("data-orionml-format") || "datetime";
    var text;
    if (format === "date") {
      text = value.date[zone];
    } else if (format === "time") {
      text = value.time[zone];
    } else {
      text = value.datetime[zone];
    }
    el.textContent = text;
    el.setAttribute("datetime", value.datetime[zone]);
  }

  function runtimeValue(path) {
    var current = ENV.runtime;
    var parts = String(path || "").split(".");
    for (var i = 0; i < parts.length; i += 1) {
      if (current === null || typeof current === "undefined") {
        return "";
      }
      current = current[parts[i]];
    }
    return asText(current);
  }

  function bindRuntimeFields(root) {
    if (!root || !root.querySelectorAll) {
      return;
    }
    root.querySelectorAll("[data-orionml-runtime]").forEach(function (el) {
      el.textContent = runtimeValue(el.getAttribute("data-orionml-runtime"));
    });
  }

  function bindTaskItems(root) {
    if (!root || !root.querySelectorAll) {
      return;
    }
    root
      .querySelectorAll('input.task-list-item-checkbox[data-orionml-task="inapplicable"]')
      .forEach(function (el) {
        el.indeterminate = true;
      });
  }

  function bindRuntimeTimes(root) {
    if (!root || !root.querySelectorAll) {
      return;
    }
    root.querySelectorAll("[data-orionml-now]").forEach(function (el) {
      updateRuntimeTime(el);
      if (el.__orionmlNowTimer) {
        clearInterval(el.__orionmlNowTimer);
        el.__orionmlNowTimer = null;
      }
      var live = el.getAttribute("data-orionml-live") || "false";
      if (live === "second" || live === "minute") {
        el.__orionmlNowTimer = setInterval(function () {
          updateRuntimeTime(el);
        }, live === "second" ? 1000 : 60000);
      }
    });
  }

  function bindDiagrams() {
    if (window.mermaid) {
      window.mermaid.initialize({ startOnLoad: false });
      window.mermaid.run({ querySelector: ".orionml-mermaid" });
    }
    if (window.katex) {
      document.querySelectorAll(".orionml-math").forEach(function (el) {
        var tex = el.getAttribute("data-orionml-tex");
        if (tex) {
          window.katex.render(tex, el, {
            throwOnError: false,
            displayMode: el.classList.contains("orionml-math--display")
          });
        }
      });
    }
    if (window.hljs) {
      window.hljs.highlightAll();
    }
    if (window.lucide && window.lucide.createIcons) {
      window.lucide.createIcons();
    }
    bindCodeBlocks(document);
  }

  // ---- public API ------------------------------------------------------

  var api = {
    get: function (group) {
      return group in active ? active[group] : null;
    },
    set: function (group, value) {
      var el = groupEls[group];
      if (!el) {
        return false;
      }
      setGroupState(el, value, false);
      refreshAssets();
      return true;
    },
    refresh: function (group) {
      if (group) {
        var el = groupEls[group];
        if (el && el.getAttribute("data-orionml-control") === "theme") {
          var value = currentTheme();
          var previous = active[group];
          active[group] = value;
          setGroupState(el, value, true);
          if (previous !== value) {
            emitChange(group, value, previous);
          }
        }
      } else {
        refreshTheme();
        return;
      }
      refreshAssets();
    },
    rescan: function () {
      scanGroups(document);
      bindRuntimeFields(document);
      bindRuntimeTimes(document);
      bindTaskItems(document);
      refreshTheme();
    },
    onChange: function (listener) {
      if (typeof listener !== "function") {
        return function () {};
      }
      listeners.push(listener);
      return function () {
        var at = listeners.indexOf(listener);
        if (at >= 0) {
          listeners.splice(at, 1);
        }
      };
    },
    hasRun: hasRun,
    runCount: runCount,
    markRun: markRun,
    env: ENV,
    now: currentNow
  };

  function init(root) {
    var scope = root || document;
    if (!scope || !scope.querySelectorAll) {
      return;
    }
    applyStoredTheme();
    scanGroups(scope);
    scope.querySelectorAll(".orionml-navbox").forEach(initNavbox);
    bindCodeSummaryLinks(scope);
    bindRuntimeFields(scope);
    bindRuntimeTimes(scope);
    bindTaskItems(scope);
    bindThemeToggles();
    if (!document.documentElement.hasAttribute(PAGE_MARK)) {
      document.documentElement.setAttribute(PAGE_MARK, "");
      bindThemeWatchers();
      bindDiagrams();
    } else {
      bindCodeBlocks(scope);
    }
    refreshTheme();
  }

  api.init = init;

  if (typeof window !== "undefined") {
    window.OrionML = window.OrionML || {};
    Object.keys(api).forEach(function (key) {
      window.OrionML[key] = api[key];
    });
    window.OrionML.init = init;
    if (!window.orionmlEnv) {
      window.orionmlEnv = ENV;
    }
    window.orionmlVariants = api;
    window.orionmlThemeInject = function () {
      refreshTheme();
    };
  }

  if (typeof document !== "undefined") {
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", function () {
        init(document);
      });
    } else {
      init(document);
    }
  }
})();
