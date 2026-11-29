<script setup lang="ts">
import { reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { useAuthStore } from '@/stores/auth'

const router = useRouter()
const auth = useAuthStore()
const loading = ref(false)
const form = reactive({
  old_password: '',
  new_password: '',
  confirm_password: '',
})

async function handleSubmit() {
  if (form.new_password !== form.confirm_password) {
    ElMessage.warning('两次输入的新密码不一致')
    return
  }
  loading.value = true
  try {
    await auth.changePassword({
      old_password: form.old_password,
      new_password: form.new_password,
    })
    ElMessage.success('密码已修改，旧会话已全部注销')
    router.push('/problems')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '修改密码失败')
  } finally {
    loading.value = false
  }
}
</script>

<template>
  <div class="auth-wrap">
    <div class="surface-card auth-card">
      <h1>修改密码</h1>
      <p v-if="auth.user?.must_change_password" class="warn-banner">
        当前账号被要求重置密码，请先设置新密码后继续使用。
      </p>
      <el-form label-position="top" @submit.prevent="handleSubmit">
        <el-form-item label="当前密码">
          <el-input v-model="form.old_password" type="password" show-password />
        </el-form-item>
        <el-form-item label="新密码 (至少 8 位)">
          <el-input v-model="form.new_password" type="password" show-password />
        </el-form-item>
        <el-form-item label="确认新密码">
          <el-input v-model="form.confirm_password" type="password" show-password />
        </el-form-item>
        <el-button type="primary" native-type="submit" :loading="loading" style="width: 100%">
          保存新密码
        </el-button>
      </el-form>
    </div>
  </div>
</template>

<style scoped>
.auth-wrap {
  min-height: calc(100vh - 56px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
}
.auth-card {
  width: 100%;
  max-width: 400px;
  padding: 28px;
}
.auth-card h1 {
  margin: 0 0 16px;
  font-size: 20px;
  font-weight: 700;
}
.warn-banner {
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--verdict-tle-bg);
  color: var(--verdict-tle);
  font-size: 13px;
  margin-bottom: 14px;
}
</style>
