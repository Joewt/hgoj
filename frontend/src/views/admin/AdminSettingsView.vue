<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import { api, extractApiError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const auth = useAuthStore()
const loading = ref(false)
const saving = ref(false)
const form = reactive({
  name: 'HGOJ',
  registration_enabled: true,
  captcha_enabled: true,
})

onMounted(async () => {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/settings')
    if (data) Object.assign(form, data)
  } finally {
    loading.value = false
  }
})

async function handleSave() {
  saving.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/admin/settings', { body: form })
    if (error || !data) throw new Error(extractApiError(error, '保存失败'))
    Object.assign(form, data)
    await auth.fetchMe()
    ElMessage.success('站点设置已保存')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '保存失败')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div v-loading="loading">
    <h1 class="title">站点设置</h1>
    <p class="sub">配置站点名称、注册开放开关与图形验证码</p>

    <div class="surface-card panel">
      <el-form label-position="top" @submit.prevent="handleSave">
        <el-form-item label="站点名称">
          <el-input v-model="form.name" style="max-width: 320px" />
        </el-form-item>
        <el-form-item label="开放用户自主注册">
          <el-switch v-model="form.registration_enabled" />
        </el-form-item>
        <el-form-item label="登录/注册启用图形验证码">
          <el-switch v-model="form.captcha_enabled" />
        </el-form-item>
        <el-button type="primary" native-type="submit" :loading="saving">保存配置</el-button>
      </el-form>
    </div>
  </div>
</template>

<style scoped>
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 18px; font-size: 13px; color: var(--text-secondary); }
.panel { padding: 20px; max-width: 520px; }
</style>
