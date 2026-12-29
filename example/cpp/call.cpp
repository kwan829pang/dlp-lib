#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <winsock2.h>
#include <ws2tcpip.h>
#else
#include <arpa/inet.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <unistd.h>
#endif

#include <iostream>
#include <string>

namespace {

#ifdef _WIN32
using socket_t = SOCKET;
const socket_t kInvalid = INVALID_SOCKET;
void close_socket(socket_t fd) { closesocket(fd); }
#else
using socket_t = int;
const socket_t kInvalid = -1;
void close_socket(socket_t fd) { close(fd); }
#endif

const char *kHost = "127.0.0.1";
const unsigned short kPort = 8787;
const char *kPayload = "secret log line\nuser=alice";

bool json_escape(const std::string &in, std::string &out) {
    out.clear();
    for (unsigned char ch : in) {
        switch (ch) {
        case '\\':
            out += "\\\\";
            break;
        case '"':
            out += "\\\"";
            break;
        case '\n':
            out += "\\n";
            break;
        case '\r':
            out += "\\r";
            break;
        case '\t':
            out += "\\t";
            break;
        default:
            if (ch < 0x20) {
                return false;
            }
            out.push_back(static_cast<char>(ch));
            break;
        }
    }
    return true;
}

bool json_unescape(const std::string &in, std::string &out) {
    out.clear();
    for (size_t i = 0; i < in.size(); ++i) {
        if (in[i] != '\\') {
            out.push_back(in[i]);
            continue;
        }
        if (i + 1 >= in.size()) {
            return false;
        }
        switch (in[++i]) {
        case '\\':
        case '"':
        case '/':
            out.push_back(in[i]);
            break;
        case 'n':
            out.push_back('\n');
            break;
        case 'r':
            out.push_back('\r');
            break;
        case 't':
            out.push_back('\t');
            break;
        default:
            return false;
        }
    }
    return true;
}

bool extract_result(const std::string &json, std::string &result) {
    const std::string key = "\"result\"";
    size_t pos = json.find(key);
    if (pos == std::string::npos) {
        return false;
    }
    pos = json.find(':', pos + key.size());
    if (pos == std::string::npos) {
        return false;
    }
    pos = json.find('"', pos + 1);
    if (pos == std::string::npos) {
        return false;
    }
    ++pos;
    std::string raw;
    while (pos < json.size()) {
        if (json[pos] == '\\') {
            if (pos + 1 >= json.size()) {
                return false;
            }
            raw.push_back(json[pos]);
            raw.push_back(json[pos + 1]);
            pos += 2;
            continue;
        }
        if (json[pos] == '"') {
            return json_unescape(raw, result);
        }
        raw.push_back(json[pos]);
        ++pos;
    }
    return false;
}

bool http_exchange(const std::string &request, std::string &response) {
#ifdef _WIN32
    WSADATA data;
    if (WSAStartup(MAKEWORD(2, 2), &data) != 0) {
        return false;
    }
#endif
    socket_t fd = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    if (fd == kInvalid) {
#ifdef _WIN32
        WSACleanup();
#endif
        return false;
    }
    sockaddr_in addr{};
    addr.sin_family = AF_INET;
    addr.sin_port = htons(kPort);
    inet_pton(AF_INET, kHost, &addr.sin_addr);
    if (connect(fd, reinterpret_cast<sockaddr *>(&addr), sizeof(addr)) != 0) {
        close_socket(fd);
#ifdef _WIN32
        WSACleanup();
#endif
        return false;
    }
    size_t sent = 0;
    while (sent < request.size()) {
        int n = send(fd, request.data() + sent, static_cast<int>(request.size() - sent), 0);
        if (n <= 0) {
            close_socket(fd);
#ifdef _WIN32
            WSACleanup();
#endif
            return false;
        }
        sent += static_cast<size_t>(n);
    }
    char buf[4096];
    response.clear();
    for (;;) {
        int n = recv(fd, buf, sizeof(buf), 0);
        if (n < 0) {
            close_socket(fd);
#ifdef _WIN32
            WSACleanup();
#endif
            return false;
        }
        if (n == 0) {
            break;
        }
        response.append(buf, static_cast<size_t>(n));
    }
    close_socket(fd);
#ifdef _WIN32
    WSACleanup();
#endif
    return true;
}

bool http_body(const std::string &response, std::string &body) {
    size_t split = response.find("\r\n\r\n");
    if (split == std::string::npos) {
        return false;
    }
    if (response.find("HTTP/1.1 200") != 0 && response.find("HTTP/1.0 200") != 0) {
        return false;
    }
    body = response.substr(split + 4);
    return true;
}

bool post_payload(const char *path, const std::string &payload, std::string &result) {
    std::string escaped;
    if (!json_escape(payload, escaped)) {
        return false;
    }
    const std::string json = std::string("{\"payload\":\"") + escaped + "\"}";
    std::string request = std::string("POST ") + path + " HTTP/1.1\r\nHost: 127.0.0.1:8787\r\n" +
                          "Content-Type: application/json\r\nConnection: close\r\nContent-Length: " +
                          std::to_string(json.size()) + "\r\n\r\n" + json;
    std::string response;
    if (!http_exchange(request, response)) {
        return false;
    }
    std::string body;
    if (!http_body(response, body)) {
        return false;
    }
    return extract_result(body, result);
}

bool health() {
    std::string request =
        "GET /health HTTP/1.1\r\nHost: 127.0.0.1:8787\r\nConnection: close\r\n\r\n";
    std::string response;
    if (!http_exchange(request, response)) {
        return false;
    }
    std::string body;
    return http_body(response, body);
}

}  // namespace

int main() {
    if (!health()) {
        std::cerr << "server is not healthy\n";
        return 1;
    }
    std::string cipher;
    if (!post_payload("/v1/obfuscate", kPayload, cipher)) {
        std::cerr << "obfuscate failed\n";
        return 1;
    }
    if (cipher.find('\n') == std::string::npos) {
        std::cerr << "newline was not preserved\n";
        return 1;
    }
    std::string plain;
    if (!post_payload("/v1/deobfuscate", cipher, plain) || plain != kPayload) {
        std::cerr << "round-trip mismatch\n";
        return 1;
    }
    std::cout << "round-trip ok\n";
    return 0;
}
