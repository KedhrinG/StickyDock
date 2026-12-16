import { api } from "../api/tauri";
import type {
  DistinctFilters,
  NoteSearchFilter,
  NoteWithWindowState,
} from "../api/types";

class NotesStore {
  notes = $state<NoteWithWindowState[]>([]);
  distinct = $state<DistinctFilters>({ colors: [], tags: [], programs: [] });
  loading = $state(false);
  filter = $state<NoteSearchFilter>({
    query: "",
    pinnedOnly: false,
    colorHex: null,
    appExe: null,
    tag: null,
    mirroredOnly: false,
    includeArchived: false,
  });

  async refresh() {
    this.loading = true;
    try {
      const [notes, distinct] = await Promise.all([
        api.listNotes(this.filter),
        api.listDistinctFilters(),
      ]);
      this.notes = notes;
      this.distinct = distinct;
    } finally {
      this.loading = false;
    }
  }

  setFilter(patch: Partial<NoteSearchFilter>) {
    this.filter = { ...this.filter, ...patch };
    void this.refresh();
  }

  resetFilters() {
    this.filter = {
      query: "",
      pinnedOnly: false,
      colorHex: null,
      appExe: null,
      tag: null,
      mirroredOnly: false,
      includeArchived: false,
    };
    void this.refresh();
  }
}

export const notesStore = new NotesStore();
