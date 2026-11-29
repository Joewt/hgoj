<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { api } from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const router = useRouter()
const auth = useAuthStore()

const loading = ref(false)
const captchaImg = ref('')
const form = reactive({
  username: '',
  email: '',
  nickname: '',
  school: '',
  password: '',
  captcha_id: '',
  captcha_code: '',
})

async function refreshCaptcha() {
  if (!auth.site.captcha_enabled) return
  const { data } = await api.POST('/api/v1/auth/captcha')
  if (data) {
    form.captcha_id = data.captcha_id
    captchaImg.value = `data:image/png;base64,${data.png_base64}`
    form.captcha_code = ''
  }
}

async function handleSubmit() {
  loading.value = true
  try {
    await auth.register({
      username: form.username,
      email: form.email,
      nickname: form.nickname || form.username,
      school: form.school || undefined,
      password: form.password,
      captcha_id: auth.site.captcha_enabled ? form.captcha_id : undefined,
      captcha_code: auth.site.captcha_enabled ? form.captcha_code : undefined,
    })
    ElMessage.success('注册成功')
    router.push('/problems')
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '注册失败')
    await refreshCaptcha()
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  if (!auth.initialized) await auth.fetchMe()
  await refreshCaptcha()
})
</script>

<template>
  <div class="auth-wrap">
    <div class="surface-card auth-card">
      <h1>注册账号</h1>
      <p class="sub">创建你的 {{ auth.site.name }} 账号</p>

      <el-form label-position="top" @submit.prevent="handleSubmit">
        <el-form-item label="用户名 (3-32位字母/数字/下划线)">
          <el-input v-model="form.username" placeholder="alice" />
        </el-form-item>

        <el-form-item label="邮箱">
          <el-input v-model="form.email" placeholder="alice@example.edu" />
        </el-form-item>

        <el-form-item label="昵称">
          <el-input v-model="form.nickname" placeholder="展示名称" />
        </el-form-item>

        <el-form-item label="学校 / 单位（可选）">
          <el-input v-model="form.school" placeholder="湖南工学院" />
        </el-form-item>

        <el-form-item label="密码 (至少 8 位)">
          <el-input v-model="form.password" type="password" show-password placeholder="至少 8 位字符" />
        </el-form-item>

        <el-form-item v-if="auth.site.captcha_enabled" label="验证码">
          <div class="captcha-row">
            <el-input v-model="form.captcha_code" placeholder="输入右侧字符" />
            <img
              v-if="captchaImg"
              :src="captchaImg"
              alt="captcha"
              class="captcha-img"
              title="点击刷新验证码"
              @click="refreshCaptcha"
            />
          </div>
        </el-form-item>

        <el-button type="primary" native-type="submit" :loading="loading" style="width: 100%; margin-top: 6px">
          注册并登录
        </el-button>
      </el-form>

      <div class="auth-footer">
        已有账号？<router-link to="/login">去登录</router-link>
      </div>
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
  max-width: 420px;
  padding: 28px;
}

.auth-card h1 {
  margin: 0;
  font-size: 20px;
  font-weight: 700;
}

.sub {
  margin: 6px 0 18px;
  font-size: 13.5px;
  color: var(--text-secondary);
}

.captcha-row {
  display: flex;
  gap: 10px;
  width: 100%;
}

.captcha-img {
  height: 32px;
  border-radius: 6px;
  border: 1px solid var(--border-default);
  cursor: pointer;
}

.auth-footer {
  margin-top: 16px;
  text-align: center;
  font-size: 13.5px;
  color: var(--text-secondary);
}

.auth-footer a {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: 500;
}
</style>
