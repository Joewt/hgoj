<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { AdminUserItem } from '@/api/client'
import UserPasskeysPanel from './UserPasskeysPanel.vue'

defineProps<{
  modelValue: boolean
  user: AdminUserItem | null
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  changed: [payload: { userId: number; count: number }]
}>()

const { t } = useI18n()
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    :title="t('adminUsers.passkeys.title', { username: user?.username ?? '' })"
    width="760px"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <UserPasskeysPanel
      v-if="modelValue && user"
      :key="user.id"
      :user-id="user.id"
      :username="user.username"
      @changed="emit('changed', $event)"
    />
    <template #footer>
      <el-button @click="emit('update:modelValue', false)">{{ t('common.actions.close') }}</el-button>
    </template>
  </el-dialog>
</template>