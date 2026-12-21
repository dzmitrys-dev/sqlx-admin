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
    toggle() {
      const root = document.documentElement;
      const next = root.dataset.theme === "dark" ? "light" : "dark";
      root.dataset.theme = next;
      localStorage.setItem("sqlx-admin-theme", next);
      document.querySelectorAll("[data-theme-label]").forEach((label) => {
        label.textContent =
          next === "dark" ? "Switch to light theme" : "Switch to dark theme";
      });
    },
  }));

  Alpine.data("recordActions", () => ({
    openDelete() {
      this.$refs.confirm.showModal();
    },
    closeDelete() {
      this.$refs.confirm.close();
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
});
