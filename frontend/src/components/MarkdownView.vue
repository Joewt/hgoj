<script setup lang="ts">
import { computed } from 'vue'
import MarkdownIt from 'markdown-it'
import DOMPurify from 'dompurify'
import katex from 'katex'
import 'katex/dist/katex.min.css'

const props = defineProps<{
  content: string
  /** Strict comment mode: disallows <img> tags and forces safe external link rel/target attributes */
  commentMode?: boolean
}>()

const md = new MarkdownIt({
  html: false,
  linkify: true,
  breaks: true,
})

function renderMath(src: string): string {
  // Display math $$...$$
  let out = src.replace(/\$\$([\s\S]+?)\$\$/g, (_m, expr: string) => {
    try {
      return katex.renderToString(expr.trim(), { displayMode: true, throwOnError: false })
    } catch {
      return expr
    }
  })
  // Inline math $...$
  out = out.replace(/(?<!\$)\$([^$\n]+?)\$(?!\$)/g, (_m, expr: string) => {
    try {
      return katex.renderToString(expr.trim(), { displayMode: false, throwOnError: false })
    } catch {
      return expr
    }
  })
  return out
}

const sanitizedHtml = computed(() => {
  if (!props.content) return ''
  const rendered = md.render(props.content)
  const withMath = renderMath(rendered)
  let clean = DOMPurify.sanitize(withMath, {
    ADD_TAGS: ['math', 'semantics', 'mrow', 'mi', 'mo', 'mn', 'msup', 'msub', 'mfrac', 'msqrt', 'annotation'],
    ADD_ATTR: ['style', 'class', 'aria-hidden', 'target', 'rel'],
    FORBID_TAGS: props.commentMode ? ['img', 'picture', 'source', 'iframe', 'video', 'audio'] : [],
  })
  if (props.commentMode) {
    clean = clean.replace(/<a\s+/gi, '<a target="_blank" rel="noopener noreferrer nofollow" ')
  }
  return clean
})
</script>

<template>
  <div class="markdown-body" v-html="sanitizedHtml" />
</template>
