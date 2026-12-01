<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import Identicon from '@/components/Identicon.vue'
import { failedAvatarUrls as failedUrls } from '@/utils/avatar'

/**
 * User avatar: renders the server-provided Gravatar-compatible `avatar_url` (d=404) and falls back
 * to a deterministic local identicon when the URL is absent or fails to load.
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
watch(
  () => props.url,
  (u) => {
    failed.value = !!u && failedUrls.has(u)
  },
  { immediate: true },
)

const showImage = computed(() => !!props.url && !failed.value)
const label = computed(() => t('profile.avatar.alt', { name: props.name || props.username }))

function onError() {
  if (props.url) failedUrls.add(props.url)
  failed.value = true
}
</script>

<template>
  <span class="user-avatar" :class="`size-${size}`" role="img" :aria-label="label">
    <img
      v-if="showImage"
      :src="url ?? undefined"
      alt=""
      loading="lazy"
      decoding="async"
      referrerpolicy="no-referrer"
      @error="onError"
    />
    <Identicon v-else :seed="username" />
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
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.size-xs { width: 24px; height: 24px; }
.size-sm { width: 32px; height: 32px; }
.size-md { width: 40px; height: 40px; }
.size-lg { width: 72px; height: 72px; }
.size-xl { width: 160px; height: 160px; }
.size-fluid { width: 100%; height: auto; aspect-ratio: 1; }
</style>
