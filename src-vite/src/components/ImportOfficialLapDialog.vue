<template>
  <ModalDialog class="w-125 h-100"
    :title="$t('settings.database.import_official_dialog_title')"
    :subtitle="$t('settings.database.import_official_select_hint')"
    @cancel="clickCancel"
  >
    <div v-if="loading" class="flex flex-1 items-center justify-center text-sm text-base-content/50">
      {{ $t('tooltip.loading') }}
    </div>
    <div v-else-if="loadError" class="flex flex-1 flex-col items-center justify-center gap-3 text-sm text-warning/80">
      <span>{{ loadError }}</span>
      <button class="t-button-default" @click="loadInfo">
        {{ $t('settings.database.import_official_retry') }}
      </button>
    </div>
    <div v-else-if="libraries.length === 0" class="flex flex-1 items-center justify-center text-sm text-base-content/50">
      {{ $t('settings.database.import_official_not_found') }}
    </div>
    <div v-else class="flex flex-col flex-1 min-h-0 overflow-hidden">
      <div class="flex items-center justify-between gap-2 px-1 h-8">
        <label class="flex items-center gap-2 cursor-pointer text-sm text-base-content/70 hover:text-base-content">
          <input type="checkbox" class="checkbox checkbox-xs checkbox-primary" :checked="allSelected" :indeterminate="someSelected && !allSelected" @change="toggleAll" />
          {{ $t('settings.database.import_official_select_all') }}
        </label>
        <div class="text-sm text-base-content/50">
          {{ formatFileSize(totalSize) }}
        </div>
      </div>

      <div class="flex-1 overflow-y-auto border border-base-content/5 bg-base-300/30 rounded-box p-1">
        <div
          v-for="lib in libraries"
          :key="lib.id"
          class="flex items-center justify-between px-3 py-2.5 rounded-box hover:bg-base-100/20 cursor-pointer transition-colors"
          :class="{ 'bg-base-100/10': selectedIds.has(lib.id) }"
          @click="toggleLib(lib.id)"
        >
          <div class="flex items-center gap-2 min-w-0">
            <input type="checkbox" class="checkbox checkbox-xs checkbox-primary" :checked="selectedIds.has(lib.id)" @click.stop @change="toggleLib(lib.id)" />
            <span class="truncate text-sm">{{ lib.name }}</span>
          </div>
          <span class="shrink-0 text-xs text-base-content/50">{{ formatFileSize(lib.dbFileSize) }}</span>
        </div>
      </div>

      <div v-if="running" class="text-sm text-warning/80 px-1 mt-2" role="status">
        {{ $t('settings.database.import_official_running') }}
      </div>
      <div v-else class="text-xs text-base-content/50 px-1 mt-2">
        {{ $t('settings.database.import_official_cache_note') }}
      </div>
      <div v-if="sourceDir" class="text-xs text-base-content/40 px-1 mt-1 truncate" :title="sourceDir">
        {{ $t('settings.database.import_official_source', { path: sourceDir }) }}
      </div>
    </div>

    <div class="flex justify-end items-center gap-4 shrink-0 pt-4">
      <button
        type="button"
        class="t-button-default"
        :disabled="isProcessing"
        @click="clickCancel"
      >
        {{ $t('msgbox.cancel') }}
      </button>
      <button
        type="button"
        class="t-button-primary"
        :disabled="!canImport"
        @click="doImport"
      >
        {{ isProcessing ? $t('settings.database.import_official_importing') : stripTrailingEllipsis($t('settings.database.import_official_button')) }}
      </button>
    </div>
  </ModalDialog>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { getOfficialLapImportInfo, isOfficialLapRunning, importOfficialLapLibraries } from '@/common/api';
import { formatFileSize, stripTrailingEllipsis } from '@/common/utils';
import ModalDialog from '@/components/ModalDialog.vue';
import { useToast } from '@/common/toast';

interface OfficialLibrary {
  id: string;
  name: string;
  dbFileSize: number;
}

const emit = defineEmits(['done', 'cancel']);
const { t } = useI18n();
const toast = useToast();

const loading = ref(true);
const loadError = ref('');
const libraries = ref<OfficialLibrary[]>([]);
const selectedIds = ref<Set<string>>(new Set());
const sourceDir = ref('');
const running = ref(false);
const isProcessing = ref(false);
let poll: ReturnType<typeof setInterval> | null = null;

const allSelected = computed(() =>
  libraries.value.length > 0 && selectedIds.value.size === libraries.value.length
);
const someSelected = computed(() => selectedIds.value.size > 0);
const totalSize = computed(() => {
  let total = 0;
  for (const id of selectedIds.value) {
    const lib = libraries.value.find(l => l.id === id);
    if (lib) total += lib.dbFileSize;
  }
  return total;
});
const canImport = computed(() =>
  !loading.value &&
  !loadError.value &&
  !running.value &&
  !isProcessing.value &&
  selectedIds.value.size > 0
);

const toggleLib = (id: string) => {
  const next = new Set(selectedIds.value);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  selectedIds.value = next;
};

const toggleAll = () => {
  if (allSelected.value) {
    selectedIds.value = new Set();
  } else {
    selectedIds.value = new Set(libraries.value.map(l => l.id));
  }
};

const refreshRunning = async () => {
  try {
    running.value = await isOfficialLapRunning();
  } catch {
    running.value = true;
  }
};

const loadInfo = async () => {
  loading.value = true;
  loadError.value = '';
  try {
    const info = await getOfficialLapImportInfo();
    running.value = Boolean(info.running);
    sourceDir.value = info.sourceDir || '';
    libraries.value = info.libraries || [];
    selectedIds.value = new Set(libraries.value.map(l => l.id));
  } catch (error: any) {
    loadError.value = error?.message || String(error);
  } finally {
    loading.value = false;
  }
};

const doImport = async () => {
  if (!canImport.value) return;
  isProcessing.value = true;
  try {
    const result = await importOfficialLapLibraries(Array.from(selectedIds.value));
    toast.success(t('settings.database.import_official_success', {
      count: result.importedCount,
      names: result.importedNames.join(', '),
    }));
    if (result.cacheWarnings?.length) {
      toast.warning(result.cacheWarnings.join('\n'), { duration: 10000 });
    }
    emit('done');
  } catch (error: any) {
    toast.error(error?.message || String(error));
  } finally {
    isProcessing.value = false;
  }
};

const clickCancel = () => {
  if (isProcessing.value) return;
  emit('cancel');
};

onMounted(() => {
  void loadInfo();
  poll = setInterval(() => {
    void refreshRunning();
  }, 2000);
});

onUnmounted(() => {
  if (poll) {
    clearInterval(poll);
    poll = null;
  }
});
</script>
