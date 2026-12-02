<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import Identicon from '@/components/Identicon.vue'
import { failedAvatarUrls as failedUrls } from '@/utils/avatar'

/**
 * User avatar: always renders the instant local identicon underneath and fades in the
 * server-provided Gravatar-compatible `avatar_url` (d=404) only after it loads, avoiding
 * any blank flash while waiting for 404 fallback.
 */
const props = withDefaults(
  defineProps<{
    url?: string | null
    username: string
    name?: string
    size?: 'xs' | 'sm' | 'md' | 'lg' | 'xl' | 'fluid'
  }>(),
  { url: null, name: '', size: 'md' },
)

const { t } = useI18n()

const failed = ref(false)
const loaded = ref(false)
watch(
  () => props.url,
  (u) => {
    failed.value = !!u && failedUrls.has(u)
    loaded.value = false
  },
  { immediate: true },
)

const tryImage = computed(() => !!props.url && !failed.value)
const label = computed(() => t('profile.avatar.alt', { name: props.name || props.username }))

function onLoad() {
  loaded.value = true
}

function onError() {
  if (props.url) failedUrls.add(props.url)
  failed.value = true
  loaded.value = false
}
</script>

<template>
  <span class="user-avatar" :class="`size-${size}`" role="img" :aria-label="label">
    <Identicon :seed="username" />
    <img
      v-if="tryImage"
      :src="url ?? undefined"
      :class="{ visible: loaded }"
      alt=""
      loading="lazy"
      decoding="async"
      referrerpolicy="no-referrer"
      @load="onLoad"
      @error="onError"
    />
  </span>
</template>

<style scoped>
.user-avatar {
  position: relative;
  display: inline-flex;
  flex: none;
  overflow: hidden;
  border-radius: 50%;
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
}
.user-avatar img {
  position: absolute;
  inset: 0;
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
  opacity: 0;
  transition: opacity var(--duration-fast) var(--ease-standard);
}
.user-avatar img.visible {
  opacity: 1;
}
.size-xs { width: 24px; height: 24px; }
.size-sm { width: 32px; height: 32px; }
.size-md { width: 40px; height: 40px; }
.size-lg { width: 72px; height: 72px; }
.size-xl { width: 160px; height: 160px; }
.size-fluid { width: 100%; height: auto; aspect-ratio: 1; }
</style>
