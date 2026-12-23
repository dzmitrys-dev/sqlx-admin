// Alpine components: the list state kept in the URL and the theme toggle.
// No fetch: every navigation is a normal page load (progressive enhancement).
document.addEventListener("alpine:init", () => {
  const { Alpine } = window;

  Alpine.data("appShell", () => ({
    sidebarOpen: false,
    get expandedValue() {
      return this.sidebarOpen ? "true" : "false";
    },
    sidebarClass() {
      return this.sidebarOpen ? "sidebar sidebar--open" : "sidebar";
    },
    init() {
      // Keep the page behind the drawer out of the tab order and the a11y tree.
      this.$watch("sidebarOpen", (open) => {
        const main = document.getElementById("main");
        if (main) {
          main.inert = open;
        }
        if (open) {
          this.$nextTick(() => this.$refs.sidebarClose?.focus());
        } else {
          this.$refs.menuButton?.focus();
        }
      });
    },
    toggleSidebar() {
      this.sidebarOpen = !this.sidebarOpen;
    },
    closeSidebar() {
      this.sidebarOpen = false;
    },
    markBusy(event) {
      const control = event.currentTarget;
      control.setAttribute("aria-busy", "true");
      control.setAttribute("aria-disabled", "true");
    },
  }));

  Alpine.data("themeToggle", () => ({
    init() {
      this.syncLabels(document.documentElement.dataset.theme);
    },
    toggle() {
      const root = document.documentElement;
      const next = root.dataset.theme === "dark" ? "light" : "dark";
      root.dataset.theme = next;
      localStorage.setItem("sqlx-admin-theme", next);
      this.syncLabels(next);
    },
    syncLabels(theme) {
      const label = theme === "dark" ? "Switch to light theme" : "Switch to dark theme";
      document.querySelectorAll("[data-theme-label]").forEach((node) => {
        node.textContent = label;
      });
      document.querySelectorAll("[data-theme-toggle]").forEach((node) => {
        node.setAttribute("aria-label", label);
      });
    },
  }));

  // One danger control armed at a time across the page: row actions and the
  // record Delete arm all read and write this store (D-06). No auto-timeout -
  // the state resets on Escape, an outside click, focus loss or another arm.
  Alpine.store("armedAction", {
    current: null,
    announcement: "",
    arm(id, label) {
      // The label may already be a question; never announce "happy?."
      const text = String(label).replace(/[.?!\s]+$/, "");
      this.current = id;
      this.announcement = `${text}. Press again to confirm, Escape to cancel.`;
    },
    cancel() {
      this.current = null;
      this.announcement = "";
    },
    isArmed(id) {
      return this.current === id;
    },
  });

  // One danger row action: the first tap arms it in place, the second falls
  // through to the browser's default submit/navigate. The native confirm
  // attributes are the no-JS path and are stripped once the arm takes over.
  Alpine.data("armedAction", () => ({
    id: "",
    armedLabel: "",
    idleLabel: "",
    busy: false,
    get armed() {
      return this.$store.armedAction.isArmed(this.id);
    },
    init() {
      this.id = this.$el.dataset.actionId || "";
      this.armedLabel = this.$el.dataset.armedLabel || "Confirm";
      this.idleLabel = this.$el.dataset.idleLabel || "";
    },
    tap(event) {
      if (this.armed) {
        if (this.busy) {
          event.preventDefault();
          return;
        }
        this.busy = true;
        return;
      }
      event.preventDefault();
      this.$store.armedAction.arm(this.id, this.armedLabel);
    },
    cancel() {
      // Only the owner clears the store: an outside click on an unarmed
      // wrapper must not disarm a different control.
      if (this.armed) {
        this.$store.armedAction.cancel();
      }
      this.busy = false;
    },
  }));

  Alpine.data("recordActions", () => ({
    busy: false,
    blur: 0,
    _token: 0,
    reduceMotion: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
    get armed() {
      return this.$store.armedAction.isArmed("record-delete");
    },
    get blurStyle() {
      return `filter: blur(${this.blur}px)`;
    },
    async deleteTap() {
      if (this.busy) {
        return;
      }
      if (!this.armed) {
        this.busy = true;
        const token = ++this._token;
        if (!this.reduceMotion) {
          this.blur = 4;
        }
        await this.wait(this.reduceMotion ? 0 : 80);
        if (token !== this._token) {
          return;
        }
        this.$store.armedAction.arm("record-delete", "Delete");
        this.blur = 0;
        await this.wait(this.reduceMotion ? 0 : 100);
        if (token !== this._token) {
          return;
        }
        this.busy = false;
      } else {
        this.busy = true;
        this.$refs.deleteForm?.submit();
      }
    },
    cancel() {
      this._token += 1;
      if (this.armed) {
        this.$store.armedAction.cancel();
      }
      this.blur = 0;
      this.busy = false;
    },
    wait(ms) {
      return new Promise((resolve) => setTimeout(resolve, ms));
    },
  }));

  Alpine.data("auditDrawer", () => ({
    before: "",
    after: "",
    openDiff(event) {
      const row = event.currentTarget.closest("tr");
      this.before = row.dataset.before || "(none)";
      this.after = row.dataset.after || "(none)";
      this.$refs.drawer.showModal();
    },
    closeDiff() {
      this.$refs.drawer.close();
    },
    closeOnBackdrop(event) {
      if (event.target === this.$refs.drawer) {
        this.closeDiff();
      }
    },
  }));

  // Guard against double submits: the button is disabled the moment the form
  // starts navigating, so a second tap cannot send the mutation twice.
  Alpine.data("recordForm", () => ({
    submitting: false,
    submit(event) {
      if (this.submitting) {
        event.preventDefault();
        return;
      }
      this.submitting = true;
      const save = event.target.querySelector('button[type="submit"]');
      if (save) {
        save.setAttribute("aria-busy", "true");
        save.setAttribute("aria-disabled", "true");
        save.disabled = true;
      }
    },
  }));

  Alpine.data("fkLookup", () => ({
    endpoint: "",
    options: [],
    init() {
      this.endpoint = this.$el.dataset.endpoint || "";
      this.options = [];
    },
    async search(term) {
      if (!this.endpoint) {
        return;
      }
      const url = new URL(this.endpoint, location.origin);
      url.searchParams.set("q", term);
      const response = await fetch(url);
      if (!response.ok) {
        return;
      }
      this.options = await response.json();
    },
  }));

  Alpine.data("dataTable", () => ({
    q: "",
    sort: "",
    dir: "asc",
    perPage: 25,
    filters: [],
    draft: { column: "", op: "eq", value: "" },
    showFilters: false,
    get valueVisible() {
      return this.draft.op !== "isnull";
    },
    get hasFilters() {
      return this.filters.length > 0;
    },
    bulkCount: 0,
    get bulkLabel() {
      if (this.bulkCount === 0) {
        return "Select rows to run an action";
      }
      return this.bulkCount === 1 ? "1 row selected" : `${this.bulkCount} rows selected`;
    },
    // The checkboxes own the external bulk form by id, so this only mirrors
    // their state into the bar and the select-all box (both enhancements).
    refreshBulk() {
      const boxes = Array.from(document.querySelectorAll('input[name="pk"]'));
      this.bulkCount = boxes.filter((box) => box.checked).length;
      const all = document.querySelector("[data-bulk-all]");
      if (all) {
        all.checked = boxes.length > 0 && this.bulkCount === boxes.length;
        all.indeterminate = this.bulkCount > 0 && this.bulkCount < boxes.length;
      }
    },
    toggleAll(event) {
      for (const box of document.querySelectorAll('input[name="pk"]')) {
        box.checked = event.target.checked;
      }
      this.refreshBulk();
    },
    toggleFilters() {
      this.showFilters = !this.showFilters;
    },
    init() {
      const params = new URLSearchParams(location.search);
      this.q = params.get("q") || "";
      this.sort = params.get("sort") || "";
      this.dir = params.get("dir") || "asc";
      this.perPage = Number(params.get("per_page")) || 25;
      for (const [key, value] of params) {
        const match = key.match(/^filter\[([^\]]+)\](?:\[([^\]]+)\])?$/);
        if (match) {
          this.filters.push({ column: match[1], op: match[2] || "eq", value });
        }
      }
    },
    setSort(event) {
      const column = event.currentTarget.value;
      this.dir = this.sort === column && this.dir === "asc" ? "desc" : "asc";
      this.sort = column;
      this.syncUrl();
    },
    addFilter() {
      if (!this.draft.column) {
        return;
      }
      this.filters.push({ ...this.draft });
      this.draft = { column: "", op: "eq", value: "" };
      this.syncUrl();
    },
    applyFilters(event) {
      event.preventDefault();
      this.syncUrl();
      window.location.reload();
    },
    removeFilter(index) {
      this.filters.splice(index, 1);
      this.syncUrl();
    },
    chipLabel(filter) {
      return `${filter.column} ${filter.op} ${filter.value}`;
    },
    removeLabel(filter) {
      return `Remove filter ${filter.column}`;
    },
    syncUrl() {
      const params = new URLSearchParams();
      if (this.q) {
        params.set("q", this.q);
      }
      if (this.sort) {
        params.set("sort", this.sort);
        params.set("dir", this.dir);
      }
      if (this.perPage !== 25) {
        params.set("per_page", String(this.perPage));
      }
      for (const filter of this.filters) {
        const key =
          filter.op === "eq"
            ? `filter[${filter.column}]`
            : `filter[${filter.column}][${filter.op}]`;
        params.append(key, filter.value);
      }
      const url = new URL(location.href);
      url.search = params.toString();
      history.replaceState(null, "", url);
    },
  }));

  // Confirmations without inline JS: the message rides a data attribute (an
  // HTML-escaped value, never JavaScript source), so an apostrophe or a quote
  // can neither break the handler nor become executable code. An armed danger
  // control has already been confirmed by its second tap, so it is skipped.
  const armedControl = (element) => {
    const wrapper = element.closest("[data-action-id]");
    const store = window.Alpine && window.Alpine.store("armedAction");
    return Boolean(store && wrapper && store.isArmed(wrapper.dataset.actionId));
  };
  document.addEventListener("submit", (event) => {
    const form = event.target;
    const button = event.submitter;
    const message = (button && button.dataset.confirm) || form.dataset.confirm;
    if (message && !armedControl(form) && !window.confirm(message)) {
      event.preventDefault();
    }
  });
  document.addEventListener("click", (event) => {
    const link = event.target.closest("a[data-confirm]");
    if (link && !armedControl(link) && !window.confirm(link.dataset.confirm)) {
      event.preventDefault();
    }
  });
});
