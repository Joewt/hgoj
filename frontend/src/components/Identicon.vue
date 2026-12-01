<script setup lang="ts">
import { computed } from 'vue'

/**
 * GitHub-style 5×5 mirrored identicon generated locally from a seed (username).
 * Deterministic, zero network requests; colors come from design tokens (--accent-*).
 */
const props = defineProps<{
  seed: string
}>()

const ACCENTS = ['blue', 'emerald', 'purple', 'amber', 'cyan', 'rose'] as const

function fnv1a(str: string): number {
  let h = 0x811c9dc5
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i)
    h = Math.imul(h, 0x01000193) >>> 0
  }
  return h >>> 0
}

const hash = computed(() => fnv1a(props.seed || '?'))
const accentClass = computed(() => `accent-${ACCENTS[hash.value % ACCENTS.length]}`)

const cells = computed(() => {
  const out: { x: number; y: number }[] = []
  const h = hash.value
  for (let y = 0; y < 5; y++) {
    for (let x = 0; x < 3; x++) {
      const bit = (h >>> (y * 3 + x + 3)) & 1
      if (!bit) continue
      out.push({ x, y })
      if (x < 2) out.push({ x: 4 - x, y })
    }
  }
  // Guarantee at least a center column so the avatar is never blank
  if (out.length === 0) out.push({ x: 2, y: 2 })
  return out
})
</script>

<template>
  <svg class="identicon" :class="accentClass" viewBox="0 0 6 6" aria-hidden="true" focusable="false">
    <rect class="identicon-bg" width="6" height="6" />
    <rect
      v-for="(c, i) in cells"
      :key="i"
      class="identicon-cell"
      :x="c.x + 0.5"
      :y="c.y + 0.5"
      width="1"
      height="1"
    />
  </svg>
</template>

<style scoped>
.identicon {
  display: block;
  width: 100%;
  height: 100%;
}
.identicon-bg {
  fill: var(--bg-subtle);
}
.accent-blue .identicon-cell { fill: var(--accent-blue); }
.accent-emerald .identicon-cell { fill: var(--accent-emerald); }
.accent-purple .identicon-cell { fill: var(--accent-purple); }
.accent-amber .identicon-cell { fill: var(--accent-amber); }
.accent-cyan .identicon-cell { fill: var(--accent-cyan); }
.accent-rose .identicon-cell { fill: var(--accent-rose); }
</style>
