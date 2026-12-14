//! Minimal StreamPU shim so upstream AFF3CT Interleaver and Puncturer
//! modules compile standalone under `cc::Build` without a full StreamPU CMake build.
#ifndef RATEMATCH_COMPARE_STREAMPU_SHIM_HPP_
#define RATEMATCH_COMPARE_STREAMPU_SHIM_HPP_

#include <cstddef>
#include <functional>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>

namespace spu
{
namespace tools
{
class invalid_argument : public std::invalid_argument
{
  public:
    invalid_argument(const std::string& /*file*/,
                     const int /*line*/,
                     const std::string& /*func*/,
                     const std::string& message = "")
      : std::invalid_argument(message)
    {
    }
};

class runtime_error : public std::runtime_error
{
  public:
    runtime_error(const std::string& /*file*/,
                  const int /*line*/,
                  const std::string& /*func*/,
                  const std::string& message = "")
      : std::runtime_error(message)
    {
    }
};

class unimplemented_error : public std::runtime_error
{
  public:
    unimplemented_error(const std::string& /*file*/,
                        const int /*line*/,
                        const std::string& /*func*/,
                        const std::string& message = "unimplemented")
      : std::runtime_error(message)
    {
    }
};

class Interface_set_seed
{
  public:
    virtual void set_seed(const int seed) = 0;
};

class Interface_get_set_n_frames
{
  public:
    virtual size_t get_n_frames() const = 0;
    virtual void set_n_frames(const size_t n_frames) = 0;
};

class Interface_clone
{
  public:
    virtual Interface_clone* clone() const = 0;
};
} // namespace tools

namespace module
{
class Module;
}

namespace runtime
{
enum status_t : int
{
    SUCCESS = 0,
    FAILURE = 1,
    FAILURE_STOP = -1,
};

class Task;

class Socket
{
    std::string name;
    void* dataptr = nullptr;

  public:
    explicit Socket(std::string name)
      : name(std::move(name))
    {
    }

    const std::string& get_name() const
    {
        return name;
    }

    template<typename T>
    inline void bind(const T* ptr)
    {
        dataptr = const_cast<void*>(static_cast<const void*>(ptr));
    }

    template<typename T, class A>
    inline void bind(const std::vector<T, A>& vec)
    {
        dataptr = const_cast<void*>(static_cast<const void*>(vec.data()));
    }

    inline void* get_dataptr() const
    {
        return dataptr;
    }
};

class Task
{
    module::Module* module = nullptr;
    std::string name;
    std::vector<Socket> sockets;
    std::function<int(module::Module&, Task&, const size_t)> codelet;
    bool replicable = false;

  public:
    Task(module::Module& module, std::string name)
      : module(&module)
      , name(std::move(name))
    {
    }

    const std::string& get_name() const
    {
        return name;
    }

    inline Socket& operator[](const size_t id)
    {
        return sockets[id];
    }

    inline size_t add_socket(const std::string& sck_name)
    {
        sockets.emplace_back(sck_name);
        return sockets.size() - 1;
    }

    inline Socket* find_socket(const std::string& sck_name)
    {
        for (auto& s : sockets)
            if (s.get_name() == sck_name) return &s;
        return nullptr;
    }

    template<typename F>
    inline void set_codelet(F&& fn)
    {
        codelet = std::forward<F>(fn);
    }

    inline void set_replicability(const bool rep)
    {
        replicable = rep;
    }

    inline int exec(const int frame_id = -1, const bool /*managed_memory*/ = true)
    {
        const size_t fid = frame_id < 0 ? 0 : static_cast<size_t>(frame_id);
        return codelet(*module, *this, fid);
    }
};
} // namespace runtime

namespace module
{
class Module
  : public tools::Interface_clone
  , public tools::Interface_get_set_n_frames
{
  protected:
    size_t n_frames = 1;
    size_t n_frames_per_wave = 1;
    std::string name;
    std::string short_name;

  public:
    std::vector<std::shared_ptr<runtime::Task>> tasks;

    Module() = default;
    virtual ~Module() = default;

    Module* clone() const override
    {
        throw tools::unimplemented_error(__FILE__, __LINE__, __func__);
    }

    inline size_t get_n_frames() const override
    {
        return n_frames;
    }

    void set_n_frames(const size_t n) override
    {
        n_frames = n;
    }

    inline size_t get_n_frames_per_wave() const
    {
        return n_frames_per_wave;
    }

    inline void set_n_frames_per_wave(const size_t n)
    {
        n_frames_per_wave = n;
    }

    inline runtime::Task& operator[](const size_t id)
    {
        return *tasks[id];
    }

    inline runtime::Socket& operator[](const std::string& tsk_sck)
    {
        const auto pos = tsk_sck.find("::");
        if (pos != std::string::npos)
        {
            const auto tsk_name = tsk_sck.substr(0, pos);
            const auto sck_name = tsk_sck.substr(pos + 2);
            for (auto& t : tasks)
                if (t->get_name() == tsk_name)
                    if (auto* s = t->find_socket(sck_name)) return *s;
        }
        throw tools::invalid_argument(__FILE__, __LINE__, __func__, tsk_sck);
    }

  protected:
    void deep_copy(const Module& /*m*/) {}

    void set_name(const std::string& n)
    {
        name = n;
    }

    void set_short_name(const std::string& n)
    {
        short_name = n;
    }

    runtime::Task& create_task(const std::string& tsk_name, const int /*id*/ = -1)
    {
        tasks.push_back(std::make_shared<runtime::Task>(*this, tsk_name));
        return *tasks.back();
    }

    template<typename T>
    size_t create_socket_in(runtime::Task& task, const std::string& sck_name, const size_t /*n_elmts*/)
    {
        return task.add_socket(sck_name);
    }

    template<typename T>
    size_t create_socket_out(runtime::Task& task, const std::string& sck_name, const size_t /*n_elmts*/)
    {
        return task.add_socket(sck_name);
    }

    template<typename F>
    void create_codelet(runtime::Task& task, F&& fn)
    {
        task.set_codelet(std::forward<F>(fn));
    }
};

class Stateful : public Module
{
  public:
    Stateful() = default;
    virtual ~Stateful() = default;

  protected:
    using Module::create_codelet;
    using Module::create_socket_in;
    using Module::create_socket_out;
    using Module::create_task;
    using Module::deep_copy;
    using Module::set_n_frames_per_wave;
    using Module::set_name;
    using Module::set_short_name;
};
} // namespace module
} // namespace spu

#endif /* RATEMATCH_COMPARE_STREAMPU_SHIM_HPP_ */
