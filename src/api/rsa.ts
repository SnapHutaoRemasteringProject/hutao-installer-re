import forge from 'node-forge'
import { Buffer } from 'buffer'

/**
 * 原 bundle 里硬编码的 RSA 公钥（index.pretty.js:56-64）。
 * 邮箱 / 密码 / 验证码都用它做 OAEP 加密后再发给 Rust 侧。
 */
const PUBLIC_KEY_PEM = `-----BEGIN RSA PUBLIC KEY-----
MIIBCgKCAQEAtjUS4JLsfCVbueTReY1E/kFBzoCQZtbSGW/BatU9BaZbgd1iIHKb
CQhs0Uf3POcavhqW2/UVTxBlhi3cfzRVBbd61FZk0Xt5EI+8SvGxVR176yobMvZt
7JcpommpY4RvfItiiag5GplLS9jrkOPlKsQiIAZaawgxL1HVpf6cPkHzfZCuzlDO
agntlYgP8wkZI+K6E63AHFRgfU7n0YO9jUPhSDPRXvGo5n/5B19L+fiPYbf++e8z
ywZVtoJ5ztJ/+6Vp+N7H/C5PEJGy9ZKHWSvTvCs8Curg2ahB8xD1aPd1XEOmkMBf
DVuD0wOHnn7I03seIOU7l0w8ojP3E+eG3QIDAQAB
-----END RSA PUBLIC KEY-----`

const publicKey = forge.pki.publicKeyFromPem(PUBLIC_KEY_PEM)

/**
 * 原 bundle 的 `T()`：
 *
 *   let a = Buffer.alloc(1);
 *   while (a.length !== 256) a = publicEncrypt({ key, padding: RSA_PKCS1_OAEP_PADDING }, Buffer.from(e));
 *   return a.toString("base64");
 *
 * OAEP 的填充带随机盐，forge 偶尔会给出不足 256 字节的密文，所以保留重试循环。
 */
export function encrypt(plain: string): string {
  let encrypted = ''
  while (encrypted.length !== 256) {
    encrypted = publicKey.encrypt(plain, 'RSA-OAEP')
  }
  return Buffer.from(encrypted, 'binary').toString('base64')
}

